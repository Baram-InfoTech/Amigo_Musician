"""완료된 빌드의 러너 배정 실패만 판별한다. GitHub API 쓰기는 별도 작업에서 한다."""
import json
import os
from pathlib import Path
import re

from actions_runs import api, list_jobs

MAX_ATTEMPTS = 5  # 첫 실행 포함. 사람이 요청한 재실행도 같은 한도를 사용한다.
UNASSIGNED = "The job was not acquired by Runner of type hosted even after multiple attempts"
WORKER = ".github/workflows/package-worker.yml"
BUILD = ".github/workflows/release-build.yml"
DRAFT = ".github/workflows/release-draft.yml"
APPLE = ".github/workflows/amm-apple.yml"


def build_job(path, name):
    # 재사용 워크플로의 작업에는 호출한 쪽의 작업 이름이 앞에 붙는다.
    if path == WORKER and name == "source":
        return True
    if path == APPLE:
        return name == "engine-packages" or re.fullmatch(r"package \(\w+\)", name) is not None
    if path == DRAFT:
        if not name.startswith("build / "):
            return False
        name = name.removeprefix("build / ")
    elif path not in {BUILD, WORKER}:
        return False
    return name in {"checks", "plugins", "verify"} or re.fullmatch(
        r"(apps|native|apple / package) \([\w-]+\)", name
    ) is not None


def supported(repo, data):
    return ((data.get("head_repository") or {}).get("full_name") == repo
            and data["head_branch"] == "main" and data["event"] == "workflow_dispatch"
            and data["path"] in {BUILD, DRAFT, APPLE, WORKER})


def candidates(repo, run, attempt):
    base = f"repos/{repo}"
    data = json.loads(api(f"{base}/actions/runs/{run}/attempts/{attempt}"))
    if (data["id"] != run or data["run_attempt"] != attempt or data["status"] != "completed"
            or not supported(repo, data)):
        raise ValueError("대상 빌드의 저장소·브랜치·실행 정보가 일치하지 않습니다.")
    jobs = list_jobs(f"{base}/actions", run, attempt)
    return assess(repo, data, jobs)


def assess(repo, data, jobs):
    """재시도 요청과 로그 검사가 같은 차수에 동일한 배정 실패 기준을 적용한다."""
    if data["conclusion"] != "failure":
        return [], "실패한 실행이 아님"
    if data["run_attempt"] >= MAX_ATTEMPTS:
        return [], "재시도 한도 도달"

    # rerun-failed-jobs는 실패한 작업을 한꺼번에 다시 실행한다.
    # 한 건이라도 원인이 다르거나 불명확하면 요청 전체를 중단한다.
    targets = []
    for job in jobs:
        if data["path"] == DRAFT and job["name"] in {"sign", "draft"} and job["conclusion"] != "skipped":
            return [], "이미 서명 또는 초안 단계에 진입함"
        if job["conclusion"] in {"skipped", "success"}:
            continue
        if (not build_job(data["path"], job["name"]) or job["conclusion"] != "cancelled"
                or job["runner_id"] != 0 or job["runner_name"] or job["steps"] != []):
            return [], "배정 전 취소 이외의 실패 또는 취소가 있음"

        # 대기열 지연 안내만으로 판단하지 않는다. 실제 배정 실패 주석이 필요하다.
        notes = json.loads(api(f"repos/{repo}/check-runs/{job['id']}/annotations?per_page=100"))
        failures = [n["message"] for n in notes if n["annotation_level"] == "failure"]
        if len(notes) >= 100 or failures != [UNASSIGNED]:
            return [], "러너 배정 실패를 확정할 수 없음"
        targets.append(job["name"])
    return targets, "러너 미배정" if targets else "대상 없음"


def main():
    repo = os.environ["GITHUB_REPOSITORY"]
    run = int(os.environ["RUN_ID"])
    # 수동 실행은 과거 차수별 판단을 재현할 뿐 재시도 권한이나 출력을 주지 않는다.
    simulate = os.environ["GITHUB_EVENT_NAME"] == "workflow_dispatch"
    if simulate:
        latest = json.loads(api(f"repos/{repo}/actions/runs/{run}"))["run_attempt"]
        attempts = range(1, min(latest, MAX_ATTEMPTS) + 1)
    else:
        attempts = [int(os.environ["ATTEMPT"])]
    with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a") as summary:
        print("## 모의 검사" if simulate else "## 러너 재시도 판단", file=summary)
        for attempt in attempts:
            targets, reason = candidates(repo, run, attempt)
            link = f"https://github.com/{repo}/actions/runs/{run}/attempts/{attempt}"
            result = f"재시도 대상 {len(targets)}개" if targets else "재시도 안 함"
            line = f"- [{run} · {attempt}차]({link}) {result} ({reason}) {' · '.join(targets)}"
            print(line)
            print(line, file=summary)
            if targets and not simulate:
                with Path(os.environ["GITHUB_OUTPUT"]).open("a") as output:
                    print("retry=true", file=output)


if __name__ == "__main__":
    main()
