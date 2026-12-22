"""실제 키·네트워크 없이 승인 전후 검사와 GitHub 초안 생성 요청을 검증한다."""
import hashlib
import json
import os
import plistlib
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import release_assets as assets
import release_draft as release
import release_sign as signing
from release_version import Release


class ReleasePipelineTests(unittest.TestCase):
    version = "1.2.3"
    tag = "1.2.3-alpha"
    sha = "a" * 64

    def setUp(self):
        out = tempfile.TemporaryDirectory()
        self.addCleanup(out.cleanup)
        self.root = Path(out.name)

    def test_engine_targets_include_apple(self):
        for engine in ("godot", "unity", "unreal"):
            names = [t.name for t in assets.TARGETS.values() if engine in t.engines]
            assets.verify_targets(engine, "\n".join(names).encode())
            names.remove("ios")
            with self.assertRaises(ValueError):
                assets.verify_targets(engine, "\n".join(names).encode())

    def test_xcframework_checks_slices_and_payload(self):
        device = dict(SupportedPlatform="ios", SupportedArchitectures=["arm64"],
                      LibraryIdentifier="device", BinaryPath="lib.a")
        sim = dict(device, SupportedPlatformVariant="simulator", LibraryIdentifier="sim",
                   SupportedArchitectures=["arm64", "x86_64"])

        def check(*entries, size=1):
            plist = plistlib.dumps({"AvailableLibraries": list(entries)})
            assets.verify_xcframework("test.xcframework", "ios", lambda _: plist, lambda _: size)

        check(sim, device)
        for entries in ((device,), (sim, sim), (device, dict(sim, SupportedArchitectures=["arm64"])),
                        (sim, dict(device, SupportedPlatform="tvos"))):
            with self.assertRaises(ValueError):
                check(*entries)
        with self.assertRaises(ValueError):
            check(device, sim, size=0)

    def test_channel(self):
        for tag in ("1.2.3", "v1.2.3"):
            self.assertFalse(release.validate_tag(tag, self.version))
        for tag in (self.tag, "v1.2.3-beta.1", "1.2.3-rc.10"):
            self.assertTrue(release.validate_tag(tag, self.version))
        for tag in ("", "1.2.30", "1.2.3-alpha\n", "1.2.3-rc.", "1.2.3/dev", "--help"):
            with self.assertRaises(ValueError, msg=tag):
                release.validate_tag(tag, self.version)

    def test_moved_tag_or_existing_release(self):
        with patch.object(release, "gh", return_value=self.sha) as gh:
            with self.assertRaises(ValueError):
                release.validate(self.tag, self.version, self.sha, "b" * 64)
            gh.assert_not_called()
            with self.assertRaises(ValueError):
                release.validate(self.tag, self.version, "b" * 64, "")
            for draft in (False, True):
                with patch.object(release, "releases", return_value=[{"tag_name": self.tag, "draft": draft}]):
                    with self.assertRaises(ValueError):
                        release.validate(self.tag, self.version, self.sha, self.sha)

    def test_exact_set_and_no_symlinks(self):
        names = assets.packages(self.version, False)
        self.assertEqual(len(names), 12)
        for name in names:
            (self.root / name).write_text("sample")
        assets.check_files(self.root, names)
        with self.assertRaises(ValueError):
            assets.check_files(self.root, assets.packages(self.version, True))
        (self.root / "extra").symlink_to(self.root / names[0])
        for allowed in (names, names + ("extra",)):
            with self.assertRaises(ValueError):
                assets.check_files(self.root, allowed)

    def test_signing_rejects_missing_keys_or_changed_inputs(self):
        paths = assets.packages(self.version, False)
        for name in paths:
            (self.root / name).write_bytes(b"build")
        env = dict(ANDROID_KEYSTORE_BASE64="dummy", ANDROID_STORE_PASSWORD="dummy",
                   GPG_PRIVATE_KEY="dummy", GPG_PASSPHRASE="dummy",
                   EXPECTED_DIGEST=hashlib.sha256(assets.checksums(self.root, paths).encode()).hexdigest())
        (self.root / paths[-1]).write_bytes(b"changed")
        for password in ("", "dummy"):
            with patch.dict(os.environ, dict(env, GPG_PASSPHRASE=password)), \
                    patch.object(signing, "DIST", self.root), patch.object(signing, "run") as runner:
                with self.assertRaisesRegex(ValueError, "다릅니다" if password else "Secret"):
                    signing.sign(Release(self.version, 1), self.root)
                runner.assert_not_called()

    @patch("release_draft.time.sleep")
    def test_draft_visibility_and_mismatch(self, sleep):
        item = dict(tag_name=self.tag, draft=True, prerelease=True, target_commitish=self.sha, assets=[])
        with patch.object(release, "releases", side_effect=[[], [], [item]]):
            self.assertEqual(release.wait_for_draft(self.tag, self.sha, True), item)
        self.assertEqual(sleep.call_count, 2)
        with patch.object(release, "releases", return_value=[]), self.assertRaises(RuntimeError):
            release.wait_for_draft(self.tag, self.sha, True)
        for change in (dict(target_commitish="main"), dict(prerelease=False),
                       dict(draft=False), dict(assets=[{}])):
            with patch.object(release, "releases", return_value=[item | change]), self.assertRaises(ValueError):
                release.wait_for_draft(self.tag, self.sha, True)

    def test_draft_only_and_uploaded_digests(self):
        folder = self.root / "signed"
        folder.mkdir()
        (self.root / "tools/ci").mkdir(parents=True)
        (self.root / "tools/ci/release-notes.md").write_text("credits")
        names = assets.packages(self.version, True) + assets.SIGNATURES
        self.assertEqual(len(names), 15)
        files = {name: folder / name for name in names}
        for name, path in files.items():
            path.write_text(name)
        draft = dict(tag_name=self.tag, draft=True, prerelease=True, id=42,
                     target_commitish=self.sha, html_url="example", assets=[])
        uploaded = dict(draft, assets=[dict(name=n, size=p.stat().st_size, state="uploaded",
                                             digest="sha256:" + assets.digest(p)) for n, p in files.items()])
        summary = self.root / "summary"
        with patch.object(release, "ROOT", self.root), patch.dict(os.environ, GITHUB_STEP_SUMMARY=str(summary)), \
                patch.object(release, "gh", side_effect=[
                    self.sha, "[[]]", "changes", "", json.dumps([[draft]]), "", json.dumps(uploaded)
                ]) as gh:
            release.draft(self.tag, self.version, self.sha, self.sha)
        create, upload = [c.args for c in gh.call_args_list if c.args[0] == "release"]
        self.assertEqual(create[:3], ("release", "create", self.tag))
        for flag in ("--draft", "--verify-tag", "--prerelease"):
            self.assertIn(flag, create)
        self.assertEqual(upload[:3], ("release", "upload", self.tag))
        self.assertNotIn("--clobber", upload)
        self.assertEqual(set(upload[3:-2]), set(map(str, files.values())))
        self.assertIn(self.tag, summary.read_text())
        with self.assertRaises(ValueError):
            release.verify_remote(dict(uploaded, draft=False), files, True)
        uploaded["assets"][0]["digest"] = "sha256:" + "0" * 64
        with self.assertRaises(ValueError):
            release.verify_remote(uploaded, files, True)
