"""러너 부족, 사용자 취소, 혼합 실패, 승인 경계와 읽기 전용 재현을 구분한다."""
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
import runner_retry as retry

REPO = "owner/repo"


def job(number=1, **overrides):
    return dict(dict(id=number, name="apple / package (tvos)", conclusion="cancelled",
                     runner_id=0, runner_name="", steps=[]), **overrides)


class RunnerRetryTests(unittest.TestCase):
    def setUp(self):
        self.run_data = dict(id=11, run_attempt=1, status="completed", conclusion="failure",
                             path=retry.BUILD, event="workflow_dispatch", head_branch="main",
                             head_repository=dict(full_name=REPO))
        self.jobs = [job()]
        self.notes = [dict(annotation_level="failure", message=retry.UNASSIGNED),
                      dict(annotation_level="notice", message="capacity constraints")]
        self.get = self.enterContext(patch.object(retry, "api", side_effect=self.read))
        self.enterContext(patch.object(retry, "list_jobs", return_value=self.jobs))

    def read(self, endpoint):
        if endpoint.endswith("/annotations?per_page=100"):
            return json.dumps(self.notes)
        return json.dumps(self.run_data)

    def targets(self):
        return retry.candidates(REPO, 11, self.run_data["run_attempt"])[0]

    def test_retry_all_and_only_unassigned(self):
        self.jobs.extend([job(2, name="apple / package (visionos)"),
                          job(3, conclusion="success"), job(4, conclusion="skipped")])
        self.assertEqual(self.targets(), [j["name"] for j in self.jobs[:2]])
        self.assertEqual(self.get.call_count, 3)

    def test_no_manual_cancel_or_other_failure(self):
        for overrides in (dict(conclusion="failure"), dict(conclusion="timed_out"),
                          dict(runner_id=21), dict(steps=[{}]), dict(runner_name="assigned"),
                          dict(name="sign"), dict(name="draft"), dict(name="deploy")):
            with self.subTest(overrides):
                self.jobs[:] = [job(), job(2, **overrides)]
                self.assertFalse(self.targets())
        self.run_data["conclusion"] = "cancelled"
        self.jobs[:] = [job()]
        self.assertFalse(self.targets())

    def test_delay_notice_or_missing_or_mixed_diagnostics(self):
        failure, notice = self.notes
        for notes in ([], [notice], [failure, dict(annotation_level="failure", message="other")]):
            self.notes = notes
            self.assertFalse(self.targets())

    def test_limit_and_workflow_boundaries(self):
        self.run_data.update(run_attempt=4, path=retry.APPLE)
        self.jobs[:] = [job(name="package (ios)")]
        self.assertTrue(self.targets())
        self.run_data["run_attempt"] = 5
        self.assertFalse(self.targets())
        for change in (dict(head_branch="fork"), dict(head_repository=dict(full_name="x/y")),
                       dict(event="pull_request"), dict(path=".github/workflows/ppa.yml"),
                       dict(status="queued"), dict(id=12)):
            with patch.dict(self.run_data, change), self.assertRaises(ValueError):
                self.targets()

    def test_release_build_only(self):
        self.run_data["path"] = retry.DRAFT
        self.jobs[:] = [job(name="build / apple / package (tvos)"),
                        job(2, name="sign", conclusion="skipped")]
        self.assertTrue(self.targets())
        for state in ("cancelled", "success", "failure"):
            self.jobs[1]["conclusion"] = state
            self.assertFalse(self.targets())

    def test_dry_run_cannot_request_retry(self):
        with TemporaryDirectory() as temp:
            out = Path(temp) / "output"
            env = dict(GITHUB_REPOSITORY=REPO, RUN_ID="11", ATTEMPT="1",
                       GITHUB_STEP_SUMMARY=str(Path(temp) / "summary"), GITHUB_OUTPUT=str(out))
            with patch.dict(os.environ, env), redirect_stdout(StringIO()):
                with patch.dict(os.environ, GITHUB_EVENT_NAME="workflow_dispatch"):
                    retry.main()
                self.assertFalse(out.exists())
                with patch.dict(os.environ, GITHUB_EVENT_NAME="workflow_run"):
                    retry.main()
                self.assertEqual(out.read_text(), "retry=true\n")
