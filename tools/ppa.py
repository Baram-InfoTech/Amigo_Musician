"""공개 커밋에서 Ubuntu 두 시리즈가 공유할 오프라인 원본과 배포판별 소스 패키지를 만든다."""
import argparse
from email.utils import formatdate
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
import tomllib

from release_contacts import debian_contacts
from release_draft import TAG
from release_version import ROOT, version_tuple

SERIES = {"noble": "24.04", "resolute": "26.04"}
NAME = "amigo-suite"
TEMPLATE = ROOT / "packaging/ppa"
# 전체 저장소의 대용량 샘플, 모바일 설치 도구, 서명 자료는 원본에 포함하지 않는다.
PATHS = """Cargo.toml Cargo.lock build.rs release.toml src runtime assets android/assets
android/native/Cargo.toml android/native/mobile.rs packaging/file-types.tsv packaging/linux
packaging/public-media.sha256 LICENSE MUSIC.md README.md skills/amigo-musician
tools/desktop-features.sh tools/stage-ai.sh tools/ace_*.py tools/ami_match.py
docs/ai-integration.md docs/file-formats.md docs/amm-ami-format.md docs/aml-format.md
docs/amr-format.md docs/module-conversion.md""".split()


def versions(version, tag, revision):
    version_tuple(version)
    match = TAG.fullmatch(tag or version)
    if not match or match[1] != version or not 1 <= revision <= 9999:
        raise ValueError("태그·제품 버전 또는 PPA 리비전을 확인하세요.")
    upstream = version + ("~" + match[2] if match[2] else "")
    return upstream, {series: f"{upstream}-1ppa{revision}~ubuntu{number}.1"
                      for series, number in SERIES.items()}


def run(*args, cwd=ROOT, **opts):
    subprocess.run(args, check=True, cwd=cwd, **opts)


def output(*args, cwd=ROOT):
    return subprocess.check_output(args, cwd=cwd, text=True).strip()


def vendor(src, temp):
    # 다른 플랫폼도 의존성 해석에는 Cargo.toml이 필요하다. 실제 빌드에 쓰는 소스만 담는다.
    cache = temp / "vendor"
    with (temp / "cargo.log").open("w") as log:
        try:
            run("cargo", "vendor", "--versioned-dirs", "--locked", cache,
                cwd=src, stdout=log, stderr=log)
        except subprocess.CalledProcessError:
            print((temp / "cargo.log").read_text()[-1400:])
            raise
    metadata = json.loads(output("cargo", "metadata", "--format-version", "1", "--frozen",
                                 "--filter-platform", "x86_64-unknown-linux-gnu", cwd=src))
    (src / ".cargo").mkdir()
    (src / ".cargo/config.toml").write_text(
        '[source.crates-io]\nreplace-with = "vendor"\n[source.vendor]\ndirectory = "vendor"\n')
    used = {p["name"] + "-" + p["version"] for p in metadata["packages"] if p["source"]}
    for crate in sorted(cache.iterdir()):
        dest = src / "vendor" / crate.name
        dest.mkdir(parents=True)
        manifest = json.loads((crate / ".cargo-checksum.json").read_text())
        files = {}
        for name, sha in manifest["files"].items():
            item = crate / name
            if crate.name not in used and name not in ("Cargo.toml", "src/lib.rs", "src/main.rs") and not item.name.upper().startswith(
                    ("LICENSE", "COPYING", "NOTICE")):
                continue
            # 일부 크레이트가 함께 배포하는 타 플랫폼 링크 파일·테스트 DLL·CMake 중간물 제외.
            if ("CMakeFiles" in item.parts or item.name in ("CMakeCache.txt", "compile_commands.json")
                    or item.suffix in (".a", ".lib", ".o", ".dll", ".exe", ".wasm", ".so", ".bin")):
                continue
            # 한 번 읽은 바이트를 검증하고 그대로 쓴다. 검사 후 원본을 다시 열지 않는다.
            data = item.read_bytes()
            if hashlib.sha256(data).hexdigest() != sha or data.startswith(b"\x7fELF"):
                raise ValueError(f"크레이트 내용 확인 필요: {crate.name}/{name}")
            files[name] = sha
            (dest / name).parent.mkdir(parents=True, exist_ok=True)
            (dest / name).write_bytes(data)
        manifest["files"] = files
        (dest / ".cargo-checksum.json").write_text(json.dumps(manifest, sort_keys=True))
    run("cargo", "metadata", "--format-version", "1", "--frozen", "--filter-platform",
        "x86_64-unknown-linux-gnu", cwd=src, stdout=subprocess.DEVNULL)


def write_packaging(deb, publish, support):
    # control은 패키지 관리자를 지정하고 rules는 앱의 기술지원 주소만 빌드에 넘긴다.
    control = (TEMPLATE / "control").read_text().replace("@PUBLISH_EMAIL@", publish)
    rules = (TEMPLATE / "rules").read_text().replace("@SUPPORT_EMAIL@", support)
    (deb / "control").write_text(control)
    (deb / "rules").write_text(rules)
    (deb / "rules").chmod(0o755)


def source(ref, tag, revision, dest):
    publish, support = debian_contacts()
    commit = output("git", "rev-parse", "--verify", "--end-of-options", ref + "^{commit}")
    epoch = output("git", "show", "-s", "--format=%ct", commit)
    date = formatdate(int(epoch), localtime=False).replace("-0000", "+0000")
    if tag and (not TAG.fullmatch(tag) or output("git", "rev-list", "-1", "refs/tags/" + tag) != commit):
        raise ValueError("지정한 태그의 커밋이 아닙니다.")
    if dest.exists() and any(dest.iterdir()):
        raise ValueError(f"출력 폴더가 비어 있어야 합니다: {dest}")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        src = work / "source"
        src.mkdir()
        run("git", "archive", "-o", work / "src.tar", commit, "--", *PATHS)
        run("tar", "-xf", work / "src.tar", "-C", src)
        version = tomllib.loads((src / "release.toml").read_text())["version"]
        if tomllib.loads((src / "Cargo.toml").read_text())["package"]["version"] != version:
            raise ValueError("Cargo 버전 불일치")
        upstream, builds = versions(version, tag, revision)
        vendor(src, work)
        # 두 업로드에서 동일한 orig 바이트를 사용한다. 패키징 템플릿과 주소는 debian/에만 둔다.
        orig = work / f"{NAME}_{upstream}.orig.tar.xz"
        run("tar", "--sort=name", "--owner=0", "--group=0", "--numeric-owner",
            "--mode=u+rwX,go+rX,go-w", "--mtime=@" + epoch, "--transform",
            f"s,^source,{NAME}-{upstream},", "-I", "xz -3 -T1", "-cf", orig, "source", cwd=work)
        deb = src / "debian"
        (deb / "source").mkdir(parents=True)
        (deb / "source/format").write_text("3.0 (quilt)\n")
        write_packaging(deb, publish, support)
        shutil.copyfile(ROOT / "tools/stage-deb.sh", deb / "stage-deb.sh")
        shutil.copyfile(src / "LICENSE", deb / "copyright")
        for series, debversion in builds.items():
            (deb / "changelog").write_text(
                f"{NAME} ({debversion}) {series}; urgency=medium\n\n"
                f"  * Build {tag or version} for Ubuntu {SERIES[series]} from {commit}.\n\n"
                f" -- Baram InfoTech LLC. <{publish}>  {date}\n")
            run("dpkg-buildpackage", "-S", "-sa", "-us", "-uc", "-d", "-nc", cwd=src)
        dest.mkdir(parents=True, exist_ok=True)
        for f in work.glob(NAME + "_*"):
            if f.is_file():
                shutil.copyfile(f, dest / f.name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ref", default="HEAD")
    parser.add_argument("--tag", default="")
    parser.add_argument("--revision", type=int, default=1)
    parser.add_argument("--output", type=Path, default=ROOT / "dist/ppa")
    args = parser.parse_args()
    source(args.ref, args.tag, args.revision, args.output.absolute())
