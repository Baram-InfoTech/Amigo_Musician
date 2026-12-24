"""Pages와 같은 빌드로 최신 공개판의 설명서만 교체한다. 승인 전에는 읽기 전용이다."""
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import uuid
import zipfile

from release_assets import SIGNATURES, digest, packages, require
from release_draft import API, REPO, TAG, gh, releases
from release_sign import sign_manifest, verify_manifest
from release_version import ROOT, Release

BOOK = "amigo-handbook.zip"
SUMS, SIG, KEY = SIGNATURES
REPLACE = (BOOK, SUMS, SIG)


def latest(items, version):
    # /releases/latest는 프리릴리스를 제외한다. 공개 일시가 가장 최근인 한 건만 본다.
    public = (r for r in items if not r["draft"] and r["published_at"])
    item = max(public, key=lambda r: (r["published_at"], r["id"]), default=None)
    if not item:
        return None
    match = TAG.fullmatch(item["tag_name"])
    if not match or match[1] != version or item.get("immutable"):
        return None
    return item


def inventory(item, version):
    assets = {a["name"]: a for a in item["assets"]}
    names = packages(version, True) + SIGNATURES
    require(len(item["assets"]) == len(names) and set(assets) == set(names),
            "기존 첨부 파일 목록이 예상과 다릅니다. 남은 임시 첨부 파일도 확인하세요.")
    for name, a in assets.items():
        require(a["state"] == "uploaded" and a["size"] > 0 and (a.get("digest") or "").startswith("sha256:"),
                f"첨부 파일을 검증할 수 없습니다: {name}")
    return assets


def snapshot(item, assets):
    # 승인 대기 중 같은 이름으로 재업로드한 파일도 감지한다.
    state = [item["id"], item["tag_name"], item["published_at"],
             sorted((n, a["id"], a["digest"], a["size"]) for n, a in assets.items())]
    return hashlib.sha256(json.dumps(state).encode()).hexdigest()


def contents(path):
    # ZIP 생성 시각, 압축기와 디렉터리 항목이 달라도 실제 경로와 바이트가 같으면 갱신하지 않는다.
    result = {}
    with zipfile.ZipFile(path) as archive:
        for entry in archive.infolist():
            if entry.is_dir():
                continue
            require(entry.filename not in result, "중복 ZIP 항목")
            with archive.open(entry) as source:
                result[entry.filename] = hashlib.file_digest(source, "sha256").digest()
    return result


def fetch(asset, dest):
    with dest.open("wb") as output:
        subprocess.run(["gh", "api", f"{API}/releases/assets/{asset['id']}",
                        "-H", "Accept: application/octet-stream"], stdout=output, check=True)
    require(asset["digest"] == "sha256:" + digest(dest), f"다운로드 검증 실패: {dest.name}")


def manifest(assets, version, book_hash):
    lines = []
    for name in packages(version, True):
        sha = book_hash if name == BOOK else assets[name]["digest"].removeprefix("sha256:")
        lines.append(f"{sha}  {name}\n")
    return "".join(lines).encode()


def check_original(assets, version, folder):
    for name in SIGNATURES:
        fetch(assets[name], folder / name)
    verify_manifest(folder / KEY, folder / SUMS)
    require((folder / SUMS).read_bytes() == manifest(assets, version, assets[BOOK]["digest"][7:]),
            "기존 서명 목록과 GitHub 패키지 지문이 일치하지 않습니다.")


def current_source(sha):
    # 문서와 무관한 후속 커밋은 허용하되 오래된 실행이 새 문서를 덮지 못하게 한다.
    head = gh("api", f"{API}/commits/main", "--jq", ".sha")
    if sha == head:
        return
    diff = json.loads(gh("api", f"{API}/compare/{sha}...{head}"))
    files = diff["files"]
    require(diff["status"] == "ahead" and len(files) < 300, "main에서 다시 실행하세요.")
    for change in files:
        for name in (change["filename"], change.get("previous_filename", "")):
            require(not name.startswith(("docs/guide/", "examples/", "samples/", "engines/Samples/",
                                         "tools/", ".github/workflows/", "android/assets/languages.js",
                                         "packaging/public-media.sha256", "MUSIC.md", "LICENSE", "release.toml")),
                    "더 최근의 문서 또는 배포 도구가 있습니다. main에서 다시 실행하세요.")


def remote_assets(item):
    return {a["id"]: a for a in json.loads(gh("api", f"{API}/releases/{item['id']}"))["assets"]}


def rename(asset_id, name):
    gh("api", "--method", "PATCH", f"{API}/releases/assets/{asset_id}", "-f", f"name={name}")


def remove(asset_id):
    gh("api", "--method", "DELETE", f"{API}/releases/assets/{asset_id}")


def publish(item, assets, folder, version):
    # 기존 자료를 지우고 업로드하면 연결 실패 시 파일이 사라진다. 세 파일을 먼저 올려 검증한다.
    prefix = "refresh-" + uuid.uuid4().hex + "-"
    staged = {n: prefix + n for n in REPLACE}
    backup = {n: prefix + "old-" + n for n in REPLACE}
    expected = {n: "sha256:" + digest(folder / n) for n in REPLACE}
    original = {a["id"]: a for a in assets.values()}
    added = {}
    with tempfile.TemporaryDirectory(dir=folder) as work:
        for n in REPLACE:
            os.link(folder / n, Path(work) / staged[n])
        try:
            gh("release", "upload", item["tag_name"], "--repo", REPO,
               *(str(Path(work) / staged[n]) for n in REPLACE))
            remote = remote_assets(item)
            added = {a["name"]: a for a in remote.values() if a["name"] in staged.values()}
            require(len(added) == len(REPLACE) and len(remote) == len(original) + len(REPLACE),
                    "임시 업로드 목록 불일치")
            for i, a in original.items():
                require((remote[i]["name"], remote[i]["digest"]) == (a["name"], a["digest"]),
                        "전송 중 기존 파일 변경")
            for n in REPLACE:
                a = added[staged[n]]
                require(a["state"] == "uploaded" and a["digest"] == expected[n], "임시 파일 검증 실패")
            recent = latest(releases(), version)
            require(recent and recent["id"] == item["id"], "최신 릴리스 변경")
            current_source(os.environ["GITHUB_SHA"])
            for n in REPLACE:
                rename(assets[n]["id"], backup[n])
                rename(added[staged[n]]["id"], n)
            live = remote_assets(item)
            for n in REPLACE:
                asset = live[added[staged[n]]["id"]]
                require(asset["name"] == n and asset["digest"] == expected[n], "교체 결과 불일치")
                fetch(asset, Path(work) / n)
            verify_manifest(folder / KEY, Path(work) / SUMS)
        except Exception:
            # PATCH 응답 유실에 대비해 요청 결과 대신 서버의 실제 이름과 ID로 복구한다.
            remote = remote_assets(item)
            for i, a in remote.items():
                if i in original:
                    continue
                # 응답이 끊긴 업로드는 이번 실행의 UUID로, 이름을 바꾼 파일은 원래 ID로만 식별한다.
                if a["name"] in staged.values() or any(i == staged_asset["id"] for staged_asset in added.values()):
                    remove(i)
            for n in REPLACE:
                i = assets[n]["id"]
                if remote[i]["name"] == backup[n]:
                    rename(i, n)
            raise
    # 새 파일 검증이 모두 끝난 후에만 이전 세 파일을 정리한다.
    for n in REPLACE:
        old = live[assets[n]["id"]]
        require(old["name"] == backup[n] and old["digest"] == assets[n]["digest"], "백업 변경 감지")
    for n in REPLACE:
        remove(assets[n]["id"])
    final = inventory(json.loads(gh("api", f"{API}/releases/{item['id']}")), version)
    for n, a in final.items():
        require(a["digest"] == expected.get(n, assets[n]["digest"]), f"최종 지문 불일치: {n}")
    print("Verified", item["tag_name"], expected[BOOK])


def report(message):
    print(message)
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a") as output:
        output.write(message + "\n")


def run(mode, folder, version, sha):
    # 별도 프로세스로 실행하는 gh, gpgv에 개인 키와 암호가 전달되지 않게 먼저 분리한다.
    if mode == "sign":
        key, phrase = os.environ.pop("GPG_PRIVATE_KEY"), os.environ.pop("GPG_PASSPHRASE")
    item = latest(releases(), version)
    if mode == "plan" and item is None:
        report(f"수정 가능한 최신 공개판이 없거나 문서 버전 {version}과 다릅니다. 첨부 파일을 유지합니다.")
        return
    require(item is not None, "최신 릴리스가 변경되었습니다.")
    assets = inventory(item, version)
    state = snapshot(item, assets)
    if mode != "plan":
        require(state == os.environ["EXPECTED_STATE"], "승인 대상 릴리스 또는 첨부 파일 변경")
    current_source(sha)
    book_hash = digest(folder / BOOK)
    with tempfile.TemporaryDirectory() as temp:
        old = Path(temp)
        check_original(assets, version, old)
        sums = manifest(assets, version, book_hash)
        if mode == "plan":
            fetch(assets[BOOK], old / BOOK)
            if contents(old / BOOK) == contents(folder / BOOK):
                report(f"{item['tag_name']} · 기존 서명과 패키지 지문 확인 완료. 설명서 내용이 같습니다.")
                return
            with Path(os.environ["GITHUB_OUTPUT"]).open("a") as out:
                out.write(f"state={state}\nchecksum={hashlib.sha256(sums).hexdigest()}\n")
            report(f"**{item['tag_name']}** · 문서 커밋 `{sha}` · 나머지 패키지 지문 일치\n\n"
                   f"설명서 SHA-256 `{assets[BOOK]['digest'][7:]}` → `{book_hash}`")
            return
        require(hashlib.sha256(sums).hexdigest() == os.environ["EXPECTED_SUMS"], "검사한 체크섬과 다릅니다.")
        (folder / KEY).write_bytes((old / KEY).read_bytes())
        (folder / SUMS).write_bytes(sums)
        if mode == "sign":
            sign_manifest(folder / SUMS, key, phrase)
        verify_manifest(folder / KEY, folder / SUMS)
        if mode == "publish":
            publish(item, assets, folder, version)


if __name__ == "__main__":
    require(os.environ["GITHUB_REPOSITORY"] == REPO and os.environ["GITHUB_REF"] == "refs/heads/main",
            "공식 main 전용입니다.")
    commit = os.environ["GITHUB_SHA"]
    require(subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == commit, "체크아웃 불일치")
    action = sys.argv[1]
    if action == "source":
        current_source(commit)
        sys.exit(0)
    require(action in ("plan", "sign", "publish"), "plan | sign | publish")
    run(action, ROOT / "handbook", Release.read((ROOT / "release.toml").read_text()).version, commit)
