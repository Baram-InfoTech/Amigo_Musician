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
import audit_build_logs as audit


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
        with patch.object(audit, "api", side_effect=pages) as api:
            self.assertEqual(len(audit.list_jobs("base", 50, 2)), 101)
            api.assert_called_with("base/runs/50/attempts/2/jobs?per_page=100&page=2")
        with patch.object(audit, "api", return_value=pages[0]), self.assertRaises(ValueError):
            audit.list_jobs("base", 50, 1)

    def test_completed_run_selects_attempt_and_reads_only_executed_jobs(self):
        metadata = dict(status="completed", id=50, run_attempt=2, conclusion="success")
        jobs = dict(total_count=2, jobs=[job(1), job(2, "skipped")])
        with patch.object(audit, "api", side_effect=[json.dumps(metadata), json.dumps(jobs), "ok"]) as api, \
                patch.dict(os.environ, GITHUB_STEP_SUMMARY=""), redirect_stdout(StringIO()) as out:
            self.assertEqual(audit.main("owner/repo", 50, None), 0)
        self.assertEqual(api.call_count, 3)
        api.assert_called_with("repos/owner/repo/actions/jobs/1/logs")
        self.assertIn("검사 1개 · 생략 1개", out.getvalue())

    def test_retry_unavailable_log(self):
        with patch.object(audit.time, "sleep"), patch.object(audit.subprocess, "run") as run:
            run.side_effect = [audit.subprocess.CompletedProcess([], 1, b""),
                               audit.subprocess.CompletedProcess([], 0, b"warning: diagnostic")]
            result = audit.inspect_job("base", job(1))
        self.assertEqual(run.call_count, 2)
        run.assert_called_with(["gh", "api", "--allow-escape-sequences", "base/jobs/1/logs"],
                               capture_output=True, timeout=60)
        self.assertIn(("warning", "도구 경고"), result)
