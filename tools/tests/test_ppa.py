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
from ppa_ref import resolve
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

    @patch("ppa_ref.output")
    def test_release_gate(self, command):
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
        ]:
            release = json.dumps(dict(tagName=name, isDraft=draft, isPrerelease=pre))
            command.side_effect = [release, "abc", remote, ""]
            with self.subTest(name=name, draft=draft, auto=auto, remote=remote):
                if accepted:
                    self.assertEqual(resolve("repo", name, auto, True), "abc")
                else:
                    with self.assertRaises(ValueError):
                        resolve("repo", name, auto, True)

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
