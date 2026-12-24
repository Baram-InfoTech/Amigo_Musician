"""재시도 판정과 원본 로그 검사에서 공유하는 읽기 전용 Actions API."""
import json
import subprocess
import time


def api(endpoint):
    # gh가 인증과 로그 다운로드 리디렉션을 처리한다. 임시 URL과 원문은 출력하지 않는다.
    command = ["gh", "api"]
    if endpoint.endswith("/logs"):
        # 색상 제어 코드가 포함된 로그도 파이프로만 수신하고, scan에서 지운다.
        command.append("--allow-escape-sequences")
    for delay in (0, 2, 6):
        time.sleep(delay)
        try:
            result = subprocess.run([*command, endpoint], capture_output=True, timeout=60)
        except subprocess.TimeoutExpired:
            continue
        if result.returncode == 0 and result.stdout.strip():
            return result.stdout.decode("utf-8-sig", errors="replace")
    raise RuntimeError("GitHub API 조회 실패")


def list_jobs(base, run, attempt):
    # 재실행 전의 실패 로그와 현재 차수의 성공 로그를 섞지 않는다.
    url = f"{base}/runs/{run}/attempts/{attempt}/jobs"
    jobs = {}
    page = 1
    while True:
        data = json.loads(api(f"{url}?per_page=100&page={page}"))
        for job in data["jobs"]:
            if job["run_id"] != run or job["run_attempt"] != attempt or job["status"] != "completed":
                raise ValueError("작업 실행 번호·차수·상태 불일치")
            jobs[job["id"]] = job
        if len(jobs) == data["total_count"] and jobs:
            return list(jobs.values())
        if len(data["jobs"]) < 100 or page * 100 >= data["total_count"]:
            raise ValueError("작업 목록 누락")
        page += 1
