"""승인된 작업에서만 APK와 체크섬에 서명한다. 배포 작업은 공개키만으로 다시 검증한다."""
import base64
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

from release_assets import DIST, SIGNATURES, check_files, checksums, packages, require
from release_version import ROOT, Release, check

ANDROID_CERT = "0e3795746cfbb37a92d9406d4688f6cabe6ee51bdb06018774b0d1789e2b7265"
GPG_FINGERPRINT = "0E3CCBD6116D2C467C9D07D01DA10AD7B44832D0"
SIGNED = ROOT / "signed"


def run(*args, data=None, env=None):
    return subprocess.check_output(args, input=data, env=env)


def android(name):
    return Path(os.environ["ANDROID_HOME"]) / "build-tools/36.0.0" / name


def sign_manifest(sums, key, phrase, *, export_key=False):
    """문서 갱신과 정식 빌드에서 같은 키를 사용하고 암호는 표준 입력으로만 넘긴다."""
    require(key and phrase, "GPG 서명 키와 암호가 필요합니다.")
    with tempfile.TemporaryDirectory() as temp:
        env = dict(os.environ, GNUPGHOME=temp)
        try:
            run("gpg", "--batch", "--import", data=key.encode(), env=env)
            if export_key:
                (sums.parent / SIGNATURES[2]).write_bytes(
                    run("gpg", "--batch", "--armor", "--export", GPG_FINGERPRINT, env=env))
            run("gpg", "--batch", "--pinentry-mode", "loopback", "--passphrase-fd", "0",
                "--armor", "--detach-sign", "--local-user", GPG_FINGERPRINT + "!", sums,
                data=phrase.encode() + b"\n", env=env)
        finally:
            subprocess.run(["gpgconf", "--kill", "gpg-agent"], env=env, check=False)


def verify_manifest(public_key, sums):
    with tempfile.TemporaryDirectory() as temp:
        ring = Path(temp) / "verify.gpg"
        run("gpg", "--batch", "--dearmor", "--output", ring, public_key)
        status = run("gpgv", "--keyring", ring, "--status-fd", "1", sums.with_suffix(".asc"), sums)
        require(b"[GNUPG:] VALIDSIG " + GPG_FINGERPRINT.encode() + b" " in status, "GPG 서명 지문 불일치")


def sign(release, work):
    # 환경값을 꺼내고 자식 프로세스에는 필요한 값만 전달한다. 로컬 시험 키로 대체하지 않는다.
    store, password, key, phrase = [os.environ.pop(k) for k in (
        "ANDROID_KEYSTORE_BASE64", "ANDROID_STORE_PASSWORD", "GPG_PRIVATE_KEY", "GPG_PASSPHRASE")]
    require(all([store, password, key, phrase]), "승인 환경에 서명 Secret 네 개를 모두 설정하세요.")
    before = packages(release.version, False)
    after = packages(release.version, True)
    check_files(DIST, before)
    original = checksums(DIST, before)
    require(hashlib.sha256(original.encode()).hexdigest() == os.environ["EXPECTED_DIGEST"],
            "검증을 마친 파일과 서명할 파일이 다릅니다.")
    SIGNED.mkdir()
    for name in before[:-1]:
        shutil.copyfile(DIST / name, SIGNED / name)
    keystore = work / "android.p12"
    keystore.write_bytes(base64.b64decode(store.strip(), validate=True))
    run(android("apksigner"), "sign", "--ks", keystore, "--ks-key-alias", "amigo",
        "--ks-pass", "env:KEY_PASS", "--key-pass", "env:KEY_PASS", "--v4-signing-enabled", "false",
        "--out", SIGNED / after[-1], DIST / before[-1], env=dict(os.environ, KEY_PASS=password))
    sums = SIGNED / "SHA256SUMS"
    sums.write_text(checksums(SIGNED, after))
    sign_manifest(sums, key, phrase, export_key=True)


def verify(release):
    names = packages(release.version, True)
    check_files(SIGNED, names + SIGNATURES)
    sums = SIGNED / "SHA256SUMS"
    require(sums.read_text() == checksums(SIGNED, names), "SHA256SUMS 불일치")
    verify_manifest(SIGNED / SIGNATURES[2], sums)
    apk = SIGNED / names[-1]
    run(android("zipalign"), "-P", "16", "-c", "4", apk)
    info = run(android("aapt"), "dump", "badging", apk).decode().splitlines()[0]
    require(f"package: name='amigo.instrument' versionCode='{release.build}' versionName='{release.version}'" in info, info)
    certs = run(android("apksigner"), "verify", "--verbose", "--print-certs", apk).decode()
    require(re.findall(r"Signer #\d+ certificate SHA-256 digest: (\w+)", certs) == [ANDROID_CERT],
            "기존 정식 Android 인증서와 다릅니다.")
    for scheme in ("v2", "v3"):
        require(re.search(rf"Verified using {scheme} .*: true", certs), f"APK {scheme} 검증 실패")
    print(f"{release.version}: Android v2/v3, GPG, {len(names)} checksums OK")


def main():
    release = Release.read((ROOT / "release.toml").read_text())
    check(ROOT, release.version)
    os.umask(0o077)
    if sys.argv[1:] == ["--sign"]:
        with tempfile.TemporaryDirectory() as tmp:
            sign(release, Path(tmp))
    elif sys.argv[1:] != ["--verify"]:
        sys.exit("usage: release_sign.py --sign|--verify")
    verify(release)


if __name__ == "__main__":
    main()
