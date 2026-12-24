"""Actions 원본 로그의 실제 진단 형식과 재실행 경계, 출력 안전성을 확인한다."""
from contextlib import redirect_stdout
from io import StringIO
import json
import os
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import actions_runs
import audit_build_logs as audit
import runner_retry


def job(number, result="success"):
    return dict(id=number, run_id=50, run_attempt=2, conclusion=result,
                name=f"apps (job-{number})", status="completed")


class LogAuditTests(unittest.TestCase):
    def test_build_diagnostics(self):
        lines = [
            "\ufeff2026-12-24T14:29:05.126Z \x1b[33mld: warning: object was built for newer iOS\x1b[0m",
            "ld: warning: object was built for newer iOS",
            "warning: File system loop found: /cache",
            "CMake Deprecation Warning at toolchain.cmake:32",
            "(node:1234) [DEP0005] DeprecationWarning: Buffer() is deprecated",
            "Note: Some input files use or override a deprecated API.",
            "ALSA lib conf.c:5208: function returned error: No such file",
            "#4 13.5 update-alternatives: warning: skip creation",
            "src/foo.cpp(47): warning C4996: unsafe",
            "error[E0277]: trait bound",
            "src/foo.cpp(90): error C1234: syntax",
            "##[error]Process completed with exit code 1.",
        ]
        found = audit.scan(lines)
        self.assertEqual(found["warning", "Apple 최소 OS 불일치"], audit.Finding(2, 1, "14:29:05"))
        self.assertEqual(sum(v.count for (level, _), v in found.items() if level == "error"), 3)
        self.assertEqual(sum(v.count for v in found.values()), len(lines))

    def test_noise(self):
        self.assertFalse(audit.scan([
            "hint: which will suppress this warning,",
            "Downloaded quick-error v2.0", "test test_error ... ok",
            "HEAD is now at abc ignore error: message",
            "test result: ok. 10 passed; 0 failed; 2 ignored",
            "if-no-files-found: error", "digest-mismatch: error",
            "warning: crate (lib) generated 1 warning",
            "##[command]echo warning: testing", "gcc -Werror -Wall",
        ]))

    def test_summary_and_annotation_are_safe(self):
        with TemporaryDirectory() as tmp:
            path = Path(tmp) / "summary"
            result = job(2)
            result["name"] = "test\n::error::[x](url)"
            lines = ["warning: keep-me-private %0A::error::", "warning: keep-me-private"]
            with patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(path)), redirect_stdout(StringIO()) as out:
                code = audit.report("owner/repo", 50, 2, "success", [(result, audit.scan(lines))])
            self.assertEqual(code, 0)
            self.assertIn("::warning ", out.getvalue())
            self.assertIn("경고 2건", path.read_text())
            self.assertIn("/runs/50/job/2", path.read_text())
            for text in (out.getvalue(), path.read_text()):
                self.assertNotIn("keep-me-private", text)
                self.assertNotIn("::error::", text)

    def test_failure_and_incomplete_logs(self):
        with patch.object(audit, "api", side_effect=RuntimeError) as api:
            self.assertFalse(audit.inspect_job("base", job(1, "skipped")))
            api.assert_not_called()
            missing = audit.inspect_job("base", job(2))
        with patch.dict(os.environ, GITHUB_STEP_SUMMARY=""), redirect_stdout(StringIO()) as out:
            for entry in [(job(1), missing), (job(2, "failure"), {}), (job(3), audit.scan(["error: broken"]))]:
                self.assertEqual(audit.report("owner/repo", 50, 2, "success", [entry]), 1)
            self.assertIn("검사 불완전", out.getvalue())

    def test_specific_attempt_and_pagination(self):
        pages = [json.dumps(dict(total_count=101, jobs=[job(n) for n in group]))
                 for group in (range(100), [100])]
        with patch.object(actions_runs, "api", side_effect=pages) as api:
            self.assertEqual(len(audit.list_jobs("base", 50, 2)), 101)
            api.assert_called_with("base/runs/50/attempts/2/jobs?per_page=100&page=2")
        with patch.object(actions_runs, "api", return_value=pages[0]), self.assertRaises(ValueError):
            audit.list_jobs("base", 50, 1)

    def test_completed_run_selects_attempt_and_reads_only_executed_jobs(self):
        metadata = dict(status="completed", id=50, run_attempt=2, conclusion="success")
        jobs = dict(total_count=2, jobs=[job(1), job(2, "skipped")])
        with patch.object(actions_runs, "api", return_value=json.dumps(jobs)), \
                patch.object(audit, "api", side_effect=[json.dumps(metadata), "ok"]) as api, \
                patch.dict(os.environ, GITHUB_STEP_SUMMARY=""), redirect_stdout(StringIO()) as out:
            self.assertEqual(audit.main("owner/repo", 50, None), 0)
        self.assertEqual(api.call_count, 2)
        api.assert_called_with("repos/owner/repo/actions/jobs/1/logs")
        self.assertIn("검사 1개 · 생략 1개", out.getvalue())

    def test_retry_unavailable_log(self):
        with patch.object(actions_runs.time, "sleep"), patch.object(actions_runs.subprocess, "run") as run:
            run.side_effect = [actions_runs.subprocess.CompletedProcess([], 1, b""),
                               actions_runs.subprocess.CompletedProcess([], 0, b"warning: diagnostic")]
            result = audit.inspect_job("base", job(1))
        self.assertEqual(run.call_count, 2)
        run.assert_called_with(["gh", "api", "--allow-escape-sequences", "base/jobs/1/logs"],
                               capture_output=True, timeout=60)
        self.assertIn(("warning", "도구 경고"), result)


class RetryAuditTests(unittest.TestCase):
    def setUp(self):
        self.repo = "owner/repo"
        self.run = dict(id=50, run_attempt=2, head_sha="abc", conclusion="failure",
                        status="completed", head_branch="main", head_repository=dict(full_name=self.repo),
                        event="workflow_dispatch", path=runner_retry.BUILD)
        self.next = dict(id=50, run_attempt=3, head_sha="abc", triggering_actor=dict(login="github-actions[bot]"))
        self.jobs = [job(1), job(2, "cancelled"), job(3, "skipped")]
        self.jobs[1].update(name="apple / package (ios)", runner_id=0, runner_name="", steps=[])
        self.notes = [dict(annotation_level="failure", message=runner_retry.UNASSIGNED)]
        self.enterContext(patch.object(runner_retry, "api", side_effect=lambda _: json.dumps(self.notes)))
        self.enterContext(patch.dict(os.environ, GITHUB_EVENT_NAME="workflow_run", GITHUB_STEP_SUMMARY=""))

    def test_wait_for_bot_and_inspect_reused_jobs(self):
        # 첫 조회 때 재시도는 아직 시작 전이고, 두 번째 조회 때 이미 4차까지 진행된 상황이다.
        replies = [json.dumps(self.run), '{"run_attempt":2}', '{"run_attempt":4}',
                   json.dumps(self.next), "warning: compile"]
        with patch.object(audit, "api", side_effect=replies) as get, \
                patch.object(audit, "list_jobs", return_value=self.jobs), \
                patch.object(audit.time, "sleep") as sleep, redirect_stdout(StringIO()) as out:
            self.assertEqual(audit.main(self.repo, 50, 2), 0)
        sleep.assert_called_once_with(10)
        self.assertTrue(get.call_args_list[3].args[0].endswith("/attempts/3"))
        get.assert_called_with("repos/owner/repo/actions/jobs/1/logs")
        self.assertIn("중간 검사 · 러너 미배정 1개", out.getvalue())
        self.assertIn("검사 1개 · 생략 1개 · 조회 실패 0개 · 실패/취소 등 1개", out.getvalue())
        self.assertIn("::warning title=apple / package (ios)", out.getvalue())
        self.assertNotIn("::error", out.getvalue())

    def test_manual_retry_and_metadata_mismatch(self):
        for change in (dict(triggering_actor=dict(login="person")), dict(triggering_actor=None),
                       dict(id=11), dict(run_attempt=4), dict(head_sha="def")):
            with self.subTest(change), patch.object(audit, "api", side_effect=[
                    '{"run_attempt":3}', json.dumps(self.next | change)]):
                self.assertFalse(audit.automatic_retry(self.repo, self.run, self.jobs))

    def test_manual_audit_does_not_wait(self):
        with patch.dict(os.environ, GITHUB_EVENT_NAME="workflow_dispatch"), \
                patch.object(audit, "api", return_value='{"run_attempt":2}'), \
                patch.object(audit.time, "sleep") as sleep:
            self.assertFalse(audit.automatic_retry(self.repo, self.run, self.jobs))
            sleep.assert_not_called()

    def test_request_never_started_or_cancelled(self):
        with patch.object(audit, "api", return_value='{"run_attempt":2}'), \
                patch.object(audit.time, "monotonic", side_effect=[0, 301]), \
                patch.object(audit.time, "sleep") as sleep:
            self.assertFalse(audit.automatic_retry(self.repo, self.run, self.jobs))
            sleep.assert_not_called()

    def test_ineligible_attempts_never_defer_failure(self):
        with patch.object(audit, "api") as get:
            for change in (dict(run_attempt=5), dict(conclusion="cancelled"), dict(path="other")):
                self.assertFalse(audit.automatic_retry(self.repo, self.run | change, self.jobs))
            self.jobs.append(job(4, "failure"))
            self.assertFalse(audit.automatic_retry(self.repo, self.run, self.jobs))
            get.assert_not_called()

    def test_final_attempt_still_fails_on_diagnostics(self):
        findings = [(job(1), audit.scan(["error: diagnostic"]))]
        with redirect_stdout(StringIO()) as intermediate:
            self.assertEqual(audit.report(self.repo, 50, 2, "failure", findings, retrying=True), 0)
        with redirect_stdout(StringIO()) as final:
            self.assertEqual(audit.report(self.repo, 50, 3, "success", findings), 1)
        self.assertIn("::warning", intermediate.getvalue())
        self.assertIn("::error", final.getvalue())
