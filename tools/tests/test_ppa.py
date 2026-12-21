"""태그·릴리스 경계와 Debian 버전 순서, 서명 전 파일 검사."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ppa import versions, write_packaging
from ppa_ref import request, resolve, stable_published
from ppa_verify import inspect_control


class PpaTests(unittest.TestCase):
    def test_package_contacts(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            publish, support = "publisher@example.org", "help@example.org"
            write_packaging(directory, publish, support)
            control = (directory / "control").read_text()
            rules = (directory / "rules").read_text()
            self.assertIn(f"Maintainer: Baram InfoTech LLC. <{publish}>", control.splitlines())
            self.assertNotIn(support, control)
            self.assertIn(f"export AMIGO_SUPPORT_EMAIL := {support}", rules.splitlines())
            self.assertNotIn(publish, rules)

    def test_order(self):
        def package(tag, revision=1, series="noble"):
            return versions("0.1.4", tag, revision)[1][series]

        sequence = [package("0.1.4-alpha"), package("0.1.4-beta.2"), package("v0.1.4-rc"),
                    package("0.1.4"), package("0.1.4", series="resolute"), package("0.1.4", 2)]
        for older, newer in zip(sequence, sequence[1:]):
            subprocess.run(["dpkg", "--compare-versions", older, "lt", newer], check=True)
        for tag, revision in [("0.1.5", 1), ("0.1.4/foo", 1), ("0.1.4", 0), ("0.1.4", 10000)]:
            with self.assertRaises(ValueError):
                package(tag, revision)

    @patch("ppa_ref.releases", return_value=[])
    @patch("ppa_ref.output")
    def test_release_gate(self, command, history):
        tag = "0.1.4"
        command.return_value = "head"
        self.assertEqual(resolve("repo", "", "", False), "head")
        with self.assertRaises(ValueError):
            resolve("repo", "", "", True)
        for name, draft, pre, auto, remote, accepted in [
            (tag, False, False, "abc", "abc", True),
            (tag, False, True, "abc", "abc", False),
            (tag, True, False, "", "abc", False),
            (tag, False, False, "xyz", "abc", False),
            (tag, False, False, "", "xyz", False),
            (tag + "-alpha", False, False, "abc", "abc", False),
            (tag + "-beta", False, True, "", "abc", True),
            (tag + "-alpha", False, True, "abc", "abc", True),
            (tag + "-alpha", False, True, "xyz", "abc", False),
            (tag + "-rc", False, True, "abc", "abc", False),
            (tag + "-rc", False, True, "", "abc", True),
        ]:
            release = json.dumps(dict(tagName=name, isDraft=draft, isPrerelease=pre))
            command.side_effect = [release, "abc", remote, ""]
            with self.subTest(name=name, draft=draft, auto=auto, remote=remote):
                if accepted:
                    self.assertEqual(resolve("repo", name, auto, True), "abc")
                else:
                    with self.assertRaises(ValueError):
                        resolve("repo", name, auto, True)

    @staticmethod
    def release(tag, pre=False, draft=False):
        return dict(tag_name=tag, draft=draft, prerelease=pre,
                    published_at=None if draft else "2026-12-21T08:27:00Z")

    @patch("ppa_ref.run")
    @patch("ppa_ref.releases")
    def test_publish_event(self, history, dispatch):
        history.return_value = [self.release("0.9.0"), self.release("1.0.0", draft=True),
                                self.release("v1.0.0-beta.1", pre=True)]
        for tag in ("0.2.2-alpha", "v0.3.0-alpha.2", "1.0.0-beta", "v1.0.0-beta.1", "1.0.0"):
            with self.subTest(tag=tag):
                request("repo", self.release(tag, pre="-" in tag), "abc")
                dispatch.assert_called_once_with("gh", "workflow", "run", "ppa.yml",
                                                 "--repo", "repo", "--ref", "main",
                                                 "-f", f"release_tag={tag}", "-f", "release_sha=abc",
                                                 "-f", "upload=true")
                dispatch.reset_mock()
        for item in (self.release("0.3.0-rc.1", pre=True), self.release("1.0.0", draft=True),
                     self.release("1.0.0", pre=True), self.release("0.3.0-beta"),
                     self.release("bad/tag"), self.release("0.3.0") | {"published_at": None}):
            request("repo", item, "abc")
        history.return_value.append(self.release("v1.0.0"))
        request("repo", self.release("0.9.1-alpha", pre=True), "abc")
        request("repo", self.release("1.1.0-beta.2", pre=True), "abc")
        dispatch.assert_not_called()
        request("repo", self.release("1.1.0"), "abc")
        dispatch.assert_called_once()

    @patch("release_draft.gh")
    def test_all_release_pages(self, gh):
        gh.return_value = json.dumps([[self.release("2.0.0-beta", pre=True)], [self.release("1.0.1")]])
        self.assertTrue(stable_published("repo"))
        gh.assert_called_once_with("api", "--paginate", "--slurp", "repos/repo/releases?per_page=100")

    @patch("ppa_ref.run")
    @patch("ppa_ref.releases", side_effect=subprocess.CalledProcessError(1, "gh"))
    def test_history_failure_stops_request(self, history, dispatch):
        with self.assertRaises(subprocess.CalledProcessError):
            request("repo", self.release("1.1.0-alpha", pre=True), "abc")
        dispatch.assert_not_called()

    @patch("ppa_ref.releases")
    @patch("ppa_ref.output")
    def test_recheck_after_approval(self, command, history):
        tag = "1.0.0-beta.1"
        view = json.dumps(dict(tagName=tag, isDraft=False, isPrerelease=True))
        command.side_effect = [view, "abc", "abc", ""]
        history.return_value = []
        self.assertEqual(resolve("repo", tag, "abc", True), "abc")
        # 빌드 후 승인 대기 중에 정식판이 공개되면 재시도와 수동 업로드도 중단한다.
        history.return_value = [self.release("1.0.0")]
        for auto in ("abc", ""):
            command.side_effect = [view]
            with self.assertRaisesRegex(ValueError, "정식판만"):
                resolve("repo", tag, auto, True)
        command.side_effect = [view, "abc", "abc", ""]
        self.assertEqual(resolve("repo", tag, "", False), "abc")

    def test_tampered_upload(self):
        with tempfile.TemporaryDirectory() as tmp:
            directory = Path(tmp)
            data = directory / "source"
            data.write_bytes(b"abc")
            checksum = hashlib.sha256(data.read_bytes()).hexdigest()
            text = "Source: amigo-suite\nVersion: 1\nDistribution: noble\n"
            for header in ("Checksums-Sha256", "Checksums-Sha1", "Files"):
                text += f"{header}:\n {checksum} 3 source\n"
            (directory / "test.changes").write_text(text)
            args = (directory, "test.changes", "1", {"source"})
            inspect_control(*args, Distribution="noble")
            with self.assertRaises(ValueError):
                inspect_control(*args, Distribution="resolute")
            data.write_bytes(b"xyz")
            with self.assertRaises(ValueError):
                inspect_control(*args, Distribution="noble")
