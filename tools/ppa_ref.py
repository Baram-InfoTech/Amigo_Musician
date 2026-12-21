"""main의 패키징 도구로 빌드할 공개 릴리스를 선택하고 서명 직전에 다시 확인한다."""
import json
import os
from pathlib import Path
import re
import sys
import tomllib

from ppa import ROOT, output, run
from release_assets import require
from release_draft import TAG, releases


def stable_published(repo):
    # 최신 릴리스가 다시 시험판이어도 과거에 공개한 1.0 이상 정식판을 놓치지 않는다.
    for item in releases(repo):
        if item["draft"] or item["prerelease"] or not item["published_at"]:
            continue
        tag = item["tag_name"]
        match = TAG.fullmatch(tag)
        if match and tag.isascii() and not match[2] and int(match[1].split(".")[0]) >= 1:
            return True
    return False


def upload_blocker(repo, tag, prerelease, *, automatic):
    """요청, 소스 빌드, 승인 직후에 같은 기준으로 배포 여부를 판단한다."""
    match = TAG.fullmatch(tag)
    if not match or not tag.isascii():
        return "지원하지 않는 태그입니다."
    suffix = match[2]
    if bool(suffix) != prerelease:
        return "태그와 GitHub 프리릴리스 설정이 일치하지 않습니다."
    if suffix:
        if automatic and suffix.split(".")[0] not in ("alpha", "beta"):
            return "자동 배포 대상 시험판은 알파와 베타입니다."
        if stable_published(repo):
            return "1.0 이상 정식판 공개 후에는 정식판만 PPA에 배포합니다."
    return None


def request(repo, release, sha):
    tag = release["tag_name"]
    if release["draft"] or not release["published_at"]:
        print("공개되지 않은 릴리스입니다.")
        return
    reason = upload_blocker(repo, tag, release["prerelease"], automatic=True)
    if reason:
        print(f"PPA 요청 생략 · {reason}")
        return
    require(sha, "공개 이벤트 커밋이 없습니다.")
    run("gh", "workflow", "run", "ppa.yml", "--repo", repo, "--ref", "main",
        "-f", f"release_tag={tag}", "-f", f"release_sha={sha}", "-f", "upload=true")


def resolve(repo, tag, automatic_sha, upload):
    if not tag:
        require(not upload and not automatic_sha, "태그 없는 main은 무서명 시험만 가능합니다.")
        return output("git", "rev-parse", "HEAD")
    match = TAG.fullmatch(tag)
    require(match and tag.isascii(), "지원하지 않는 태그입니다.")
    release = json.loads(output("gh", "release", "view", tag, "--repo", repo,
                                "--json", "isDraft,isPrerelease,tagName"))
    require(not release["isDraft"] and release["tagName"] == tag, "공개한 릴리스만 허용됩니다.")
    if upload or automatic_sha:
        reason = upload_blocker(repo, tag, release["isPrerelease"], automatic=bool(automatic_sha))
        require(not reason, reason)
    ref = "refs/tags/" + tag
    commit = output("git", "rev-parse", "--verify", ref + "^{commit}")
    if automatic_sha:
        require(commit == automatic_sha, "태그가 공개 이벤트 시점의 커밋과 다릅니다.")
    require(output("gh", "api", f"repos/{repo}/commits/{ref}", "--jq", ".sha") == commit,
            "원격 태그가 변경되었습니다.")
    output("git", "merge-base", "--is-ancestor", commit, "HEAD")
    return commit


if __name__ == "__main__":
    env = os.environ
    if sys.argv[1:] == ["--request"]:
        event = json.loads(Path(env["GITHUB_EVENT_PATH"]).read_text())
        request(env["GITHUB_REPOSITORY"], event["release"], env["GITHUB_SHA"])
        sys.exit(0)
    tag = env["TAG"]
    sha = resolve(env["GITHUB_REPOSITORY"], tag, env["AUTO_SHA"], env["UPLOAD"] == "true")
    require(re.fullmatch("[1-9][0-9]{0,3}", env["REVISION"]), "리비전은 1~9999입니다.")
    require(env.get("EXPECTED_SHA", sha) == sha, "검증한 커밋과 다릅니다.")
    print("sha=" + sha)
    print("version=" + (tag or tomllib.loads((ROOT / "release.toml").read_text())["version"]))
