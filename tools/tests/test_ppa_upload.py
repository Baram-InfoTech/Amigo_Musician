"""Launchpad가 일부 배포판만 접수한 경우를 네트워크 없이 재현한다."""
from contextlib import redirect_stdout
from io import StringIO
from pathlib import Path
from subprocess import CompletedProcess
import sys
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ppa_upload import upload

TARGET = "ppa:example/amigo"
NOBLE = "amigo-suite_0.2.0~alpha-1ppa1~ubuntu24.04.1_source.changes"
RESOLUTE = NOBLE.replace("24.04", "26.04")
REFUSED = """Uploading to ppa (via ftp to ppa.launchpad.net):
  Uploading amigo-suite_0.2.0~alpha-1ppa1~ubuntu26.04.1.dsc: 550 Requested action not taken: internal server error
Note: This error might indicate a problem with your passive_ftp setting.
"""


class PpaUploadTests(unittest.TestCase):
    def simulate(self, files, responses, expected_files, waits, status):
        with patch("ppa_upload.subprocess.run") as run, patch("ppa_upload.time.sleep") as sleep, \
                redirect_stdout(StringIO()):
            run.side_effect = [CompletedProcess([], rc, log) for rc, log in responses]
            self.assertEqual(upload(TARGET, files), status)
            self.assertEqual([c.args[0] for c in run.call_args_list],
                             [["dput", TARGET, f] for f in expected_files])
            self.assertEqual([c.args[0] for c in sleep.call_args_list], waits)

    def test_second_series_only(self):
        self.simulate([NOBLE, RESOLUTE], [(0, "OK"), (1, REFUSED), (0, "OK")],
                      [NOBLE, RESOLUTE, RESOLUTE], [30], 0)

    def test_limit(self):
        self.simulate([RESOLUTE], [(1, REFUSED)] * 3, [RESOLUTE] * 3, [30, 90], 1)

    def test_stop_on_uncertain_or_permanent_error(self):
        for log in (REFUSED.replace(".dsc:", "_source.changes:"),
                    REFUSED.replace("internal server error", "permission denied"),
                    "Uploading other.dsc: done.\n" + REFUSED,
                    "Connection lost", "Signature verification failed"):
            with self.subTest(log=log):
                self.simulate([RESOLUTE], [(2, log)], [RESOLUTE], [], 2)
