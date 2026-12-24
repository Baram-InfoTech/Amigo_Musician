"""상위 실행은 성공한 작업을 재사용하고 하위 빌드의 마지막 결과만 반영한다."""
import json
import os
from pathlib import Path
import subprocess
import sys
import time

from actions_runs import api, list_jobs
from runner_retry import MAX_ATTEMPTS, WORKER, assess, supported


def read_worker(repo, parent, worker, sha):
    # 검색 결과에서 최신 실행을 고르지 않는다. dispatch가 반환한 번호와 출처를 매번 대조한다.
    data = json.loads(api(f"repos/{repo}/actions/runs/{worker}"))
    if data["id"] != worker or data["head_sha"] != sha:
        raise ValueError("하위 실행 번호 또는 커밋 불일치")
    # 등록 직후에는 GitHub가 run-name 대신 워크플로 이름을 돌려줄 수 있다.
    # 대기 중에는 조회만 한다. 결과 채택 또는 재시도 직전 확정된 출처를 모두 검증한다.
    if data["status"] == "completed":
        if not supported(repo, data) or data["path"] != WORKER:
            raise ValueError("하위 실행 저장소 또는 경로 불일치")
        if data["actor"]["login"] != "github-actions[bot]":
            raise ValueError("하위 실행 요청자 불일치")
        if data["display_title"] != f"Amigo workers · {parent}":
            raise ValueError("상위 실행 번호 불일치")
    return data


def retry(repo, worker):
    # GET과 달리 쓰기는 중복 전송하지 않는다. 다음 조회에서 차수 증가까지 확인한다.
    subprocess.run(["gh", "api", "--method", "POST", "--silent",
                    f"repos/{repo}/actions/runs/{worker}/rerun-failed-jobs"],
                   check=True, timeout=60)


def request_audit(repo, worker, attempt):
    # GITHUB_TOKEN으로 시작한 하위 빌드는 workflow_run에 의존하지 않는다.
    # 차수가 명시된 읽기 전용 검사를 요청하고 실행 링크를 상위 로그에 남긴다.
    subprocess.run(["gh", "workflow", "run", "build-log-audit.yml", "--repo", repo, "--ref", "main",
                    "-f", f"run_id={worker}", "-f", f"attempt={attempt}"], check=True, timeout=60)


def supervise(repo, parent, worker, sha, summary):
    url = f"https://github.com/{repo}/actions/runs/{worker}"
    print(f"## [무서명 빌드 {worker}]({url})", file=summary)
    print(url)
    requested = audited = 0
    deadline = time.monotonic() + 180 * 60
    while time.monotonic() < deadline:
        data = read_worker(repo, parent, worker, sha)
        attempt = data["run_attempt"]
        if not 1 <= attempt <= MAX_ATTEMPTS:
            raise ValueError("빌드 재시도 한도를 초과했습니다.")
        if attempt <= requested:
            # POST 직후 짧은 시간 동안 직전 차수의 완료 상태가 반환될 수 있다.
            if time.monotonic() >= ack_deadline:
                raise RuntimeError("요청한 다음 차수가 시작되지 않았습니다.")
            time.sleep(10)
            continue
        # 다음 차수 시작을 확인한 뒤에만 이전 차수를 검사해야 자동 재시도로 판정된다.
        # 같은 상태를 여러 번 읽거나 중간 차수를 건너뛰어도 각 검사 요청은 한 번만 보낸다.
        while audited < attempt - 1:
            request_audit(repo, worker, audited + 1)
            audited += 1
        if data["status"] != "completed":
            time.sleep(20)
            continue
        link = f"[{attempt}차]({url}/attempts/{attempt})"
        jobs = list_jobs(f"repos/{repo}/actions", worker, attempt)
        if data["conclusion"] == "success":
            request_audit(repo, worker, attempt)
            # 서명·최종 검증에 넘기기 전에 조립과 소스 검사를 포함한 작업 완료를 확인한다.
            passed = {j["name"] for j in jobs if j["conclusion"] == "success"}
            if not {"source", "checks", "plugins"} <= passed or any(
                j["conclusion"] != "success" and not (
                    j["name"] == "apple / engine-packages" and j["conclusion"] == "skipped"
                ) for j in jobs
            ):
                raise ValueError("필수 작업이 완료되지 않았습니다.")
            print(f"- {link} 성공 · {len(passed)}개 작업 통과", file=summary)
            return
        targets, reason = assess(repo, data, jobs)
        if not targets:
            request_audit(repo, worker, attempt)
            print(f"- {link} 중단 · {reason}", file=summary)
            raise RuntimeError(f"하위 빌드 {attempt}차 중단 · {reason}")
        delay = 30 * attempt
        message = f"러너 미배정 · {', '.join(targets)} · {delay}초 뒤 재시도"
        print(f"::warning::{message} {url}/attempts/{attempt}")
        print(f"- {link} {message}", file=summary, flush=True)
        time.sleep(delay)
        current = read_worker(repo, parent, worker, sha)
        if (current["run_attempt"], current["status"], current["conclusion"]) != (
                attempt, "completed", "failure"):
            continue  # 대기 중 이미 재실행되었다면 중복 요청하지 않는다.
        retry(repo, worker)
        requested = attempt
        ack_deadline = time.monotonic() + 300
    raise RuntimeError("하위 빌드 대기 시간 초과")


if __name__ == "__main__":
    try:
        with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a") as out:
            supervise(os.environ["GITHUB_REPOSITORY"], int(os.environ["GITHUB_RUN_ID"]),
                      int(os.environ["WORKER_ID"]), os.environ["GITHUB_SHA"], out)
    except (KeyError, ValueError, RuntimeError, OSError, subprocess.SubprocessError) as exc:
        print(f"::error::전체 빌드를 완료할 수 없습니다. {exc}")
        sys.exit(1)
