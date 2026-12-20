"""main의 패키징 도구로 빌드할 공개 릴리스를 선택하고 서명 직전에 다시 확인한다."""
import json
import os
import re
import tomllib

from ppa import ROOT, TAG, output
from release_assets import require


def resolve(repo, tag, automatic_sha, upload):
    if not tag:
        require(not upload and not automatic_sha, "태그 없는 main은 무서명 시험만 가능합니다.")
        return output("git", "rev-parse", "HEAD")
    match = TAG.fullmatch(tag)
    require(match and tag.isascii(), "지원하지 않는 태그입니다.")
    release = json.loads(output("gh", "release", "view", tag, "--repo", repo,
                                "--json", "isDraft,isPrerelease,tagName"))
    require(not release["isDraft"] and release["tagName"] == tag, "공개한 릴리스만 허용됩니다.")
    ref = "refs/tags/" + tag
    commit = output("git", "rev-parse", "--verify", ref + "^{commit}")
    if automatic_sha:
        require(not match[2] and not release["isPrerelease"] and commit == automatic_sha,
                "자동 배포는 공개 이벤트 시점의 정식판만 허용됩니다.")
    require(output("gh", "api", f"repos/{repo}/commits/{ref}", "--jq", ".sha") == commit,
            "원격 태그가 변경되었습니다.")
    output("git", "merge-base", "--is-ancestor", commit, "HEAD")
    return commit


if __name__ == "__main__":
    env = os.environ
    tag = env["TAG"]
    sha = resolve(env["GITHUB_REPOSITORY"], tag, env["AUTO_SHA"], env["UPLOAD"] == "true")
    require(re.fullmatch("[1-9][0-9]{0,3}", env["REVISION"]), "리비전은 1~9999입니다.")
    require(env.get("EXPECTED_SHA", sha) == sha, "검증한 커밋과 다릅니다.")
    print("sha=" + sha)
    print("version=" + (tag or tomllib.loads((ROOT / "release.toml").read_text())["version"]))
