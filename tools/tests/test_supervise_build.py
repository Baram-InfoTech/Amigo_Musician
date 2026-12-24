"""실제 GitHub 쓰기 없이 상위 빌드의 실행 연결과 재시도 경계를 검증한다."""
from contextlib import redirect_stdout
from io import StringIO
import json
from pathlib import Path
import sys
import unittest
from unittest.mock import call, patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import runner_retry
import supervise_build as controller

REPO = "owner/repo"


def run_data(attempt, conclusion="failure", **overrides):
    return dict(id=42, run_attempt=attempt, conclusion=conclusion, head_sha="abc",
                path=runner_retry.WORKER, head_branch="main", event="workflow_dispatch",
                head_repository={"full_name": REPO}, actor={"login": "github-actions[bot]"},
                display_title="Amigo workers · 17", status="completed" if conclusion else "queued") | overrides


SUCCESS = [dict(name=n, conclusion="success") for n in ("source", "checks", "plugins")]
CANCEL = dict(name="apple / package (ios)", id=11, conclusion="cancelled", steps=[],
              runner_id=0, runner_name="")


class ControllerTests(unittest.TestCase):
    def setUp(self):
        self.audit = self.enterContext(patch.object(controller, "request_audit"))
        self.sleep = self.enterContext(patch.object(controller.time, "sleep"))
        self.write = self.enterContext(patch.object(controller.subprocess, "run"))
        self.jobs = self.enterContext(patch.object(controller, "list_jobs", return_value=[CANCEL]))
        self.enterContext(patch.object(runner_retry, "api", return_value=json.dumps([
            dict(annotation_level="failure", message=runner_retry.UNASSIGNED)])))
        self.log = self.enterContext(redirect_stdout(StringIO()))
        self.summary = StringIO()

    def supervise(self, *runs):
        with patch.object(controller, "api", side_effect=[json.dumps(r) for r in runs]):
            controller.supervise(REPO, 17, 42, "abc", self.summary)

    def test_recovers_once_despite_stale_response(self):
        failure = run_data(1)
        self.jobs.side_effect = [[CANCEL], SUCCESS]
        self.supervise(failure, failure, failure, run_data(2, None), run_data(2, "success"))
        self.write.assert_called_once_with(
            ["gh", "api", "--method", "POST", "--silent", "repos/owner/repo/actions/runs/42/rerun-failed-jobs"],
            check=True, timeout=60)
        self.assertEqual(self.sleep.call_args_list, [call(30), call(10), call(20)])
        self.assertEqual(self.audit.call_args_list, [call(REPO, 42, 1), call(REPO, 42, 2)])
        self.assertIn("::warning::", self.log.getvalue())
        self.assertIn("2차", self.summary.getvalue())

    def test_manual_retry_during_delay(self):
        self.jobs.side_effect = [[CANCEL], SUCCESS]
        self.supervise(run_data(1), run_data(2, None), run_data(2, "success"))
        self.write.assert_not_called()

    def test_limit(self):
        with self.assertRaisesRegex(RuntimeError, "한도"):
            self.supervise(*(run_data(i) for i in [1, 1, 2, 2, 3, 3, 4, 4, 5]))
        self.assertEqual(self.write.call_count, 4)
        self.assertEqual(self.audit.call_args_list, [call(REPO, 42, i) for i in range(1, 6)])
        self.assertEqual(self.sleep.call_args_list, [call(n) for n in (30, 60, 90, 120)])

    def test_other_failures_or_cancel(self):
        for result, job in (("cancelled", CANCEL), ("failure", CANCEL | dict(conclusion="failure")),
                            ("failure", CANCEL | dict(runner_id=1))):
            self.jobs.return_value = [job]
            with self.assertRaises(RuntimeError):
                self.supervise(run_data(1, result))
        self.write.assert_not_called()

    def test_run_identity(self):
        for field in (dict(id=12), dict(head_sha="def"), dict(actor={"login": "person"}),
                      dict(path=runner_retry.BUILD), dict(display_title="Amigo workers · 123"),
                      dict(head_branch="other"), dict(head_repository={"full_name": "fork/repo"})):
            with self.subTest(field), self.assertRaises(ValueError):
                self.supervise(run_data(1, **field))
        self.write.assert_not_called()

    def test_pending_title_is_not_final(self):
        self.jobs.return_value = SUCCESS
        self.supervise(run_data(1, None, display_title="Compile Amigo packages"),
                       run_data(1, "success"))
        self.write.assert_not_called()
        with self.assertRaises(ValueError):
            self.supervise(run_data(1, None, head_sha="other"))

    def test_delayed_poll_schedules_all_attempts_once(self):
        self.jobs.return_value = SUCCESS
        self.supervise(run_data(3, None), run_data(3, None), run_data(3, "success"))
        self.assertEqual(self.audit.call_args_list, [call(REPO, 42, i) for i in range(1, 4)])

    def test_missing_checks(self):
        self.jobs.return_value = SUCCESS[1:]
        with self.assertRaises(ValueError):
            self.supervise(run_data(1, "success"))
        self.write.assert_not_called()
