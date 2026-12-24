"""일회용 키와 메모리 내 릴리스로 문서 변경, 승인, 교체와 중간 실패를 재현한다."""
import copy
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import refresh_handbook as book
import release_sign as signing


class SourceTests(unittest.TestCase):
    @patch.object(book, "gh")
    def test_stale_approval(self, gh):
        for change in ({"filename": "docs/guide/index.html"},
                       {"filename": "elsewhere", "previous_filename": "docs/guide/tutorial.js"},
                       {"filename": "tools/refresh_handbook.py"}):
            gh.side_effect = ["new", json.dumps(dict(status="ahead", files=[change]))]
            with self.assertRaisesRegex(ValueError, "더 최근"):
                book.current_source("old")
        gh.side_effect = ["new", json.dumps(dict(status="ahead", files=[{"filename": "README.dev.md"}]))]
        book.current_source("old")


class RefreshTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.work = Path(temp.name)
        self.version = "0.3.0"
        self.release = dict(id=42, tag_name="0.3.0-alpha", draft=False, published_at="2026-12-22", assets=[])
        self.data = {}
        self.names = book.packages(self.version, True)
        self.enterContext(patch.dict(os.environ, GITHUB_SHA="abc", GITHUB_REF="refs/heads/main",
                                               GITHUB_OUTPUT=str(self.work / "out"),
                                               GITHUB_STEP_SUMMARY=str(self.work / "summary")))
        self.enterContext(patch.object(book, "releases", side_effect=lambda: [copy.deepcopy(self.release)]))
        self.enterContext(patch.object(book, "current_source"))
        self.enterContext(patch.object(book, "fetch", side_effect=self.fetch))
        self.enterContext(patch.object(book, "gh", side_effect=self.github))
        self.enterContext(patch.object(book, "verify_manifest"))
        self.fail_at = 0
        self.patches = 0
        self.serial = 0
        for name in self.names:
            self.add(name, name.encode())
        self.zip("old")
        self.replace(book.BOOK, (self.work / book.BOOK).read_bytes())
        self.add(book.KEY, b"key")
        self.add(book.SIG, b"signature")
        self.add(book.SUMS, self.sums())
        self.initial = copy.deepcopy(self.release)
        self.zip("new")

    def zip(self, data, year=2026):
        with zipfile.ZipFile(self.work / book.BOOK, "w") as archive:
            archive.writestr(zipfile.ZipInfo("musician-guide/index.html", (year, 1, 1, 0, 0, 0)), data)

    def sums(self):
        hashes = {a["name"]: a["digest"][7:] for a in self.release["assets"]}
        return "".join(f"{hashes[n]}  {n}\n" for n in self.names).encode()

    def add(self, name, data):
        self.serial += 1
        self.release["assets"].append(dict(name=name, id=self.serial, state="uploaded", size=len(data),
                                           digest="sha256:" + hashlib.sha256(data).hexdigest()))
        self.data[self.serial] = data

    def replace(self, name, data):
        self.release["assets"].remove(next(a for a in self.release["assets"] if a["name"] == name))
        self.add(name, data)

    def fetch(self, a, path):
        path.write_bytes(self.data[a["id"]])

    def github(self, *args):
        if args[:2] == ("release", "upload"):
            self.assertNotIn("--clobber", args)
            for path in args[5:]:
                self.add(Path(path).name, Path(path).read_bytes())
            return ""
        if args == ("api", f"{book.API}/releases/42"):
            return json.dumps(self.release)
        self.assertEqual(args[:2], ("api", "--method"))
        i = int(args[3].split("/")[-1])
        row = next(a for a in self.release["assets"] if a["id"] == i)
        if args[2] == "DELETE":
            self.release["assets"].remove(row)
        else:
            self.assertEqual(args[2], "PATCH")
            name = args[5].removeprefix("name=")
            self.assertNotIn(name, [a["name"] for a in self.release["assets"]])
            row["name"] = name
            self.patches += 1
            if self.patches == self.fail_at:
                raise RuntimeError("lost response")

    def plan(self):
        book.run("plan", self.work, self.version, "abc")
        plan = dict(line.split("=") for line in (self.work / "out").read_text().splitlines())
        os.environ.update(EXPECTED_STATE=plan["state"], EXPECTED_SUMS=plan["checksum"])
        (self.work / book.SIG).write_bytes(b"new signature")

    def test_latest_includes_preview_without_falling_back_to_wrong_version(self):
        stable = self.release | dict(published_at="2026-11-10", tag_name="0.3.0")
        draft = self.release | dict(published_at=None, draft=True)
        self.assertEqual(book.latest([stable, draft, self.release], self.version), self.release)
        for change in (dict(immutable=True), dict(tag_name="0.4.0"), dict(tag_name="unknown")):
            self.assertIsNone(book.latest([stable, self.release | change], self.version))
        self.assertIsNone(book.latest([draft], self.version))

    def test_no_approval_for_identical_contents(self):
        self.zip("old", 2025)
        book.run("plan", self.work, self.version, "abc")
        self.assertFalse((self.work / "out").exists())
        self.assertEqual(self.initial, self.release)

    def test_unsigned_package_change_rejected(self):
        self.replace(self.names[0], b"changed")
        with self.assertRaisesRegex(ValueError, "기존 서명 목록"):
            book.run("plan", self.work, self.version, "abc")

    def test_changed_after_plan(self):
        self.plan()
        self.zip("changed")
        with self.assertRaisesRegex(ValueError, "체크섬"):
            book.run("publish", self.work, self.version, "abc")
        self.replace(book.SIG, b"signature")
        with self.assertRaisesRegex(ValueError, "승인 대상"):
            book.run("publish", self.work, self.version, "abc")
        self.assertEqual(self.patches, 0)

    def test_changed_publish(self):
        self.plan()
        book.run("publish", self.work, self.version, "abc")
        new = book.inventory(self.release, self.version)
        old = book.inventory(self.initial, self.version)
        self.assertEqual(set(book.REPLACE), {n for n in new if new[n] != old[n]})
        self.assertEqual(self.sums(), self.data[new[book.SUMS]["id"]])

    def test_partial_upload_cleanup(self):
        self.plan()

        def partial(*args):
            if args[:2] == ("release", "upload"):
                self.github(*args[:6])
                raise RuntimeError("partial upload")
            return self.github(*args)

        with patch.object(book, "gh", side_effect=partial), self.assertRaisesRegex(RuntimeError, "partial upload"):
            book.run("publish", self.work, self.version, "abc")
        self.assertEqual(self.release, self.initial)

    def test_lost_response_reverts_every_rename(self):
        self.plan()
        for step in range(1, 7):
            self.patches = 0
            self.fail_at = step
            with self.assertRaisesRegex(RuntimeError, "lost response"):
                book.run("publish", self.work, self.version, "abc")
            self.assertEqual(self.release, self.initial)

    @unittest.skipUnless(shutil.which("gpg") and shutil.which("gpgv"), "GPG required")
    def test_isolated_signing_and_tampering(self):
        # 운영 키나 로그인한 사용자의 키링을 건드리지 않는다.
        with tempfile.TemporaryDirectory() as home, patch.dict(os.environ, GNUPGHOME=home):
            def gpg(*args):
                return subprocess.check_output(["gpg", "--batch", "--pinentry-mode", "loopback",
                                                "--passphrase", "test", *args])
            gpg("--quick-generate-key", "Handbook Test", "ed25519", "sign", "1d")
            fingerprint = next(line.split(":")[9] for line in gpg("--with-colons", "--list-keys").decode().splitlines()
                               if line.startswith("fpr:"))
            key = gpg("--armor", "--export-secret-keys", fingerprint).decode()
            folder = self.work
            sums = folder / book.SUMS
            sums.write_bytes(self.sums())
            with patch.object(signing, "GPG_FINGERPRINT", fingerprint):
                signing.sign_manifest(sums, key, "test", export_key=True)
                signing.verify_manifest(folder / book.KEY, sums)
                for name in book.SIGNATURES:
                    self.replace(name, (folder / name).read_bytes())
                # 승인 단계와 공개 단계를 서로 다른 작업 폴더에서 실행한다.
                self.enterContext(patch.object(book, "verify_manifest", signing.verify_manifest))
                self.plan()
                signed = folder / "sign"
                signed.mkdir()
                shutil.copyfile(folder / book.BOOK, signed / book.BOOK)
                os.environ.update(GPG_PRIVATE_KEY=key, GPG_PASSPHRASE="test")
                book.run("sign", signed, self.version, "abc")
                shutil.copyfile(signed / book.SIG, folder / book.SIG)
                book.run("publish", folder, self.version, "abc")
                sums.write_bytes(b"modified")
                with self.assertRaises(subprocess.CalledProcessError):
                    signing.verify_manifest(folder / book.KEY, sums)
            subprocess.run(["gpgconf", "--kill", "gpg-agent"], check=True)
