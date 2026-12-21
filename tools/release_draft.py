"""태그의 커밋을 확인하고 승인된 파일만 GitHub 초안에 첨부한다."""
import json
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import time

from release_assets import SIGNATURES, check_files, digest, packages, require
from release_version import ROOT, check

REPO = "Baram-InfoTech/Amigo_Musician"
API = f"repos/{REPO}"
TAG = re.compile(r"v?(\d+\.\d+\.\d+)(?:-((?:alpha|beta|rc)(?:\.\d+)?))?")


def gh(*args):
    return subprocess.check_output(["gh", *args], text=True).strip()


def validate_tag(tag, version):
    match = TAG.fullmatch(tag)
    require(match and match[1] == version, f"태그 {tag}와 제품 버전 {version} 확인 필요")
    return bool(match[2])


def releases(repo=REPO):
    pages = json.loads(gh("api", "--paginate", "--slurp", f"repos/{repo}/releases?per_page=100"))
    return [item for page in pages for item in page]


def validate(tag, version, sha, pushed):
    preview = validate_tag(tag, version)
    require(not pushed or sha == pushed, "태그를 푸시한 커밋과 main이 다릅니다.")
    require(gh("api", f"{API}/commits/refs/tags/{tag}", "--jq", ".sha") == sha,
            "원격 태그와 빌드한 커밋이 다릅니다.")
    require(not any(r["tag_name"] == tag for r in releases()), "이미 존재하는 릴리스나 초안은 변경하지 않습니다.")
    return preview


def verify_remote(remote, files, preview):
    require(remote["draft"] and remote["prerelease"] == preview, "릴리스 공개 상태 확인 필요")
    assets = remote["assets"]
    require(len(assets) == len(files) and {a["name"] for a in assets} == set(files), "첨부 파일 목록 불일치")
    for asset in assets:
        path = files[asset["name"]]
        require(asset["state"] == "uploaded" and asset["size"] == path.stat().st_size
                and asset["digest"] == "sha256:" + digest(path), f"업로드 검증 실패: {path.name}")


def wait_for_draft(tag, sha, preview):
    # 생성 직후에는 목록에 초안이 나타나기까지 시간이 걸릴 수 있다.
    # 생성·업로드 요청을 반복하면 중복 배포가 생길 수 있으므로 조회만 재시도한다.
    for delay in (0, 1, 2, 4, 8, 15, 30):
        if delay:
            time.sleep(delay)
        matches = [r for r in releases() if r["tag_name"] == tag]
        if not matches:
            continue
        require(len(matches) == 1, f"{tag} 릴리스가 여러 개입니다.")
        item = matches[0]
        require(item["draft"] and item["prerelease"] == preview
                and item["target_commitish"] == sha and not item["assets"],
                f"{tag} 공개 상태, 대상 커밋 또는 첨부 파일이 예상과 다릅니다.")
        return item
    raise RuntimeError(f"{tag} 초안을 만들었지만 목록에서 확인하지 못했습니다. 릴리스 목록을 확인하세요.")


def draft(tag, version, sha, pushed):
    folder = ROOT / "signed"
    names = packages(version, True) + SIGNATURES
    check_files(folder, names)
    files = {n: folder / n for n in names}
    preview = validate(tag, version, sha, pushed)
    notes = (ROOT / "tools/ci/release-notes.md").read_text()
    changes = gh("api", "--method", "POST", f"{API}/releases/generate-notes",
                 "-f", f"tag_name={tag}", "-f", f"target_commitish={sha}", "--jq", ".body")
    # 공개하지 않는 초안만 생성한다. 중간 실패 시 이미 올라간 파일을 덮어쓰지 않는다.
    with tempfile.TemporaryDirectory() as temp:
        body = Path(temp) / "notes.md"
        body.write_text(notes + "\n" + changes + "\n")
        gh("release", "create", tag, "--repo", REPO, "--verify-tag", "--draft",
           *(["--prerelease"] if preview else []), "--title", f"Amigo Suite {tag}",
           "--target", sha, "--notes-file", str(body))
    item = wait_for_draft(tag, sha, preview)
    gh("release", "upload", tag, *map(str, files.values()), "--repo", REPO)
    remote = json.loads(gh("api", f"{API}/releases/{item['id']}"))
    require(remote["tag_name"] == tag, "릴리스 태그가 바뀌었습니다.")
    verify_remote(remote, files, preview)
    print(remote["html_url"])
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a") as summary:
        summary.write(f"[{tag} 릴리스 초안]({remote['html_url']}) · {len(files)}개 파일 SHA-256 확인 완료\n")


def main():
    env = os.environ
    require(env["GITHUB_REPOSITORY"] == REPO and env["GITHUB_REF"] == "refs/heads/main", "공식 main 전용입니다.")
    sha = env["GITHUB_SHA"]
    require(subprocess.check_output(["git", "rev-parse", "HEAD"], text=True).strip() == sha, "체크아웃 불일치")
    tag, pushed = env["RELEASE_TAG"], env["PUSH_SHA"]
    version = check(ROOT)
    if sys.argv[1:] == ["validate"]:
        if tag or pushed:
            validate(tag, version, sha, pushed)
        print(tag or "Unsigned test", sha)
    elif sys.argv[1:] == ["draft"]:
        draft(tag, version, sha, pushed)
    else:
        sys.exit("usage: release_draft.py validate|draft")


if __name__ == "__main__":
    main()
