"""완료된 GitHub Actions 실행의 원본 작업 로그를 읽기 전용으로 검사한다."""
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import sys
import time

from actions_runs import api, list_jobs
from runner_retry import assess, supported

ANSI = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
STAMP = re.compile(r"^\d{4}-\d\d-\d\dT(\d\d:\d\d:\d\d)(?:\.\d+)?Z\s*")
# 명령 인수, 의존성 이름(error-code), 테스트 성공 통계가 일반 오류로 잡히지 않도록
# 도구별 진단 형식부터 검사한다. 한 줄을 여러 규칙에 중복 집계하지 않는다.
RULES = [
    ("error", "Actions 오류", r"^##\[error\]|^::error(?: |::)"),
    ("warning", "오디오 장치", r"^ALSA lib "),
    ("error", "컴파일·링크 오류",
     r"^(?:ld(?:\.lld)?: (?:error:|library not found|framework not found|undefined symbols)|undefined reference to |collect2: error:)|\bfatal error\b"),
    ("error", "빌드 오류", r"(?:^|\s)(?:fatal|error)(?:\[\w+\]| [A-Z]+\d+)?\s*:|^CMake Error\b|^E: |^\[ERROR\]"),
    ("error", "작업 실패",
     r"^(?:FAILURE:|FAILED:|FAILED \(|test result: FAILED|Traceback \(most recent call last\):|thread .* panicked at|ninja: build stopped|make(?:\[\d+\])?: \*\*\* )"),
    ("error", "빌드 중단", r"^(?:npm (?:ERR!|error) |Failed to |panic:|The following tests FAILED:|##\[fatal\])"),
    ("warning", "Apple 최소 OS 불일치", r"was built for newer|built for .* than being linked|newer .* than being linked"),
    ("warning", "CMake 호환성", r"^CMake Deprecation Warning"),
    ("warning", "CMake 경고", r"^CMake Warning\b"),
    ("warning", "Node.js 지원 중단", r"\[DEP\d+\]|Node\.js \d+ is deprecated"),
    ("warning", "Java 사용 중단 API", r"^Note: .*uses? or overrides? a deprecated API"),
    ("warning", "경로 순환", r"File system loop found"),
    ("warning", "링커 경고", r"^ld(?:\.lld)?: warning:|warning: linker stderr:"),
    ("warning", "패키지 의존성", r"(?:dpkg-shlibdeps|update-alternatives): warning:|Makefile:\d+: warning:"),
    ("warning", "Actions 경고", r"^##\[warning\]|^::warning(?: |::)"),
    ("warning", "사용 중단 예정", r"\bis deprecated\b|\bdeprecated and will be removed\b"),
    ("warning", "도구 경고",
     r"(?:^|\s)(?:warn(?:ing)?(?: [A-Z]+\d+)?\s*:|(?:Deprecation|Future|User|Runtime|Syntax)Warning:)|^\[WARN(?:ING)?\]|^W: |^npm warn\b|^(?:WARN(?:ING)?|deprecation warning)\s+[\[(]|^##\[warn\]"),
]
DIAGNOSTICS = [(level, reason, re.compile(pattern, re.I)) for level, reason, pattern in RULES]


@dataclass
class Finding:
    count: int
    line: int
    clock: str


def scan(lines):
    findings = {}
    for number, raw in enumerate(lines, 1):
        line = ANSI.sub("", raw.lstrip("\ufeff")).strip()
        timestamp = STAMP.match(line)
        if timestamp:
            line = line[timestamp.end():]
        if line.startswith(("hint:", "##[command]", "##[group]", "HEAD is now at ")):
            continue
        if re.match(r"warning: .+ generated \d+ warnings?\b", line):
            continue  # Cargo가 앞서 출력한 개별 경고의 개수를 다시 집계하지 않는다.
        for level, reason, pattern in DIAGNOSTICS:
            if pattern.search(line):
                key = (level, reason)
                if key not in findings:
                    findings[key] = Finding(0, number, timestamp[1] if timestamp else "")
                findings[key].count += 1
                break
    return findings


def inspect_job(base, job):
    if job["conclusion"] == "skipped":
        return {}
    try:
        return scan(api(f"{base}/jobs/{job['id']}/logs").splitlines())
    except RuntimeError:
        return {("error", "원본 로그 조회 실패"): Finding(1, 0, "")}


def automatic_retry(repo, data, jobs):
    """재시도 대상이라는 예측만으로는 실패를 숨기지 않는다."""
    if data["conclusion"] != "failure" or not supported(repo, data):
        return False
    targets, _ = assess(repo, data, jobs)
    if not targets:
        return False

    # 두 워크플로는 동시에 시작한다. 최대 120초의 재시도 지연과 러너 대기를 감안한다.
    # 과거 차수를 수동 검사할 때는 이미 기록된 다음 차수만 확인한다.
    run, attempt = data["id"], data["run_attempt"]
    url = f"repos/{repo}/actions/runs/{run}"
    wait = os.getenv("GITHUB_EVENT_NAME") == "workflow_run"
    deadline = time.monotonic() + 300
    while True:
        current = json.loads(api(url))
        if current["run_attempt"] > attempt:
            # 검사가 늦어져 여러 차수가 지났어도 바로 다음 차수의 요청자만 인정한다.
            following = json.loads(api(f"{url}/attempts/{attempt + 1}"))
            return (following["id"] == run and following["run_attempt"] == attempt + 1
                    and following["head_sha"] == data["head_sha"]
                    and (following.get("triggering_actor") or {}).get("login") == "github-actions[bot]")
        if not wait or time.monotonic() >= deadline:
            return False
        time.sleep(10)


def report(repo, run, attempt, conclusion, results, *, retrying=False):
    url = f"https://github.com/{repo}/actions/runs/{run}"
    totals = Counter()
    rows = []
    skipped = failed = missing = deferred = 0
    for job, findings in results:
        if job["conclusion"] == "skipped":
            skipped += 1
            continue
        # 작업 이름에도 외부 입력이 들어갈 수 있다. 로그 내용은 주석이나 Markdown으로 재출력하지 않는다.
        label = re.sub(r"[^a-zA-Z0-9가-힣 ./_()-]", " ", job["name"])[:90]
        link = f"{url}/job/{job['id']}"
        if retrying and job["conclusion"] == "cancelled":
            # 미배정 작업에는 원본 로그가 생기지 않는다. 누락 오류와 중복 집계하지 않는다.
            deferred += 1
            rows.append(f"| 경고 | [{label}]({link}) | 러너 미배정 · 자동 재시도 | — | — |")
            print(f"::warning title={label}::러너 미배정 · {attempt + 1}차 자동 재시도 {link}")
            continue
        severity = "warning"
        details = []
        if job["conclusion"] not in ("success", "neutral"):
            failed += 1
            severity = "error"
            rows.append(f"| 오류 | [{label}]({link}) | 작업 {job['conclusion']} | — | — |")
        for (level, reason), item in findings.items():
            is_error = level == "error" and not retrying
            if is_error:
                severity = "error"
            where = f"{item.line}행 {item.clock}" if item.line else "—"
            if not item.line:
                missing += 1
            else:
                totals[level] += item.count
            details.append(f"{reason} {item.count}건" + (f" ({item.clock} UTC)" if item.clock else ""))
            tag = "오류" if is_error else "경고"
            rows.append(f"| {tag} | [{label}]({link}) | {reason} | {item.count} | {where} |")
        if details or severity == "error":
            detail = ", ".join(details)
            print(f"::{severity} title={label}::{job['conclusion']} {detail} {link}")
    checked = len(results) - skipped - missing - deferred
    summary = [
        f"## [실행 {run} · {attempt}차]({url}/attempts/{attempt}) 원본 로그 검사",
        f"원래 실행 {conclusion} · 검사 {checked}개 · 생략 {skipped}개 · 조회 실패 {missing}개 · 실패/취소 등 {failed + deferred}개",
        f"**진단 행 기준 경고 {totals['warning']}건 · 오류 {totals['error']}건**",
    ]
    if retrying:
        summary.append(f"**중간 검사 · 러너 미배정 {deferred}개 경고** · "
                       f"[{attempt + 1}차 자동 재시도]({url}/attempts/{attempt + 1})를 확인했습니다. "
                       "이번 차수는 경고만 표시하고 최종 차수에서 전체 로그를 다시 판정합니다.")
    if missing:
        summary.append("**검사 불완전** · 로그를 읽은 작업만 집계했습니다.")
    if rows:
        summary.append("| 등급 | 원본 작업 | 구분 | 건수 | 첫 발생 (로그 행 · UTC) |\n"
                       "|---|---|---|---:|---|\n" + "\n".join(rows))
    text = "\n\n".join(summary)
    print(text)
    if os.getenv("GITHUB_STEP_SUMMARY"):
        with Path(os.environ["GITHUB_STEP_SUMMARY"]).open("a", encoding="utf-8") as out:
            print(text, file=out)
    if retrying:
        return 0
    return int(bool(failed or missing or totals["error"] or conclusion not in ("success", "neutral", "skipped")))


def main(repo, run, attempt):
    base = f"repos/{repo}/actions"
    endpoint = f"{base}/runs/{run}" + (f"/attempts/{attempt}" if attempt else "")
    data = json.loads(api(endpoint))
    if (data["status"] != "completed" or data["id"] != run
            or (attempt and data["run_attempt"] != attempt)):
        raise ValueError("완료된 실행과 차수를 확인하세요.")
    attempt = data["run_attempt"]
    jobs = list_jobs(base, run, attempt)
    retrying = automatic_retry(repo, data, jobs)

    def inspect(job):
        if retrying and job["conclusion"] == "cancelled":
            return {}  # 러너가 없었으므로 로그 다운로드를 반복하지 않는다.
        return inspect_job(base, job)

    with ThreadPoolExecutor(max_workers=4) as pool:
        results = list(zip(jobs, pool.map(inspect, jobs), strict=True))
    return report(repo, run, attempt, data["conclusion"], results, retrying=retrying)


if __name__ == "__main__":
    try:
        number = int(sys.argv[1])
        selected = int(sys.argv[2]) if len(sys.argv) > 2 and sys.argv[2] else None
        if number < 1 or (selected is not None and selected < 1):
            raise ValueError()
        sys.exit(main(os.environ["GITHUB_REPOSITORY"], number, selected))
    except (RuntimeError, KeyError, IndexError, ValueError, OSError):
        print("::error::로그 검사 불완전. 실행 번호, 완료 상태, 로그 보관 기간과 Actions 읽기 권한을 확인하세요.")
        sys.exit(1)
