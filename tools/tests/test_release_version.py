"""격리된 릴리스 매니페스트로 동기화, 중단 복구, 반복 패키징을 검사한다."""
from concurrent.futures import ThreadPoolExecutor
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile
import tomllib
import unittest
from xml.etree import ElementTree

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import release_version as release


class ReleaseVersionTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.initial = {"version": "0.1.0", "build": 15}
        manifests = {
            release.RELEASE: 'version = "0.1.0"\nbuild = 15\n',
            release.ANDROID: '<manifest xmlns:android="http://schemas.android.com/apk/res/android" '
                             'android:versionCode="15" android:versionName="0.1.0"/>\n',
            release.UNITY: '{"name":"com.amigo.audio","version":"0.1.0"}',
            release.UNREAL: '{"FileVersion":3,"Version":15,"VersionName":"0.1.0"}',
            "Cargo.lock": 'version = 4\n',
        }
        for path, name in release.CRATES.items():
            package = f'name = "{name}"\nversion = "0.1.0"\n'
            manifests[path] = '[package]\n' + package + '[dependencies]\nzip = "9"\n'
            manifests["Cargo.lock"] += '\n[[package]]\n' + package
        self.files = manifests.keys()
        for path, contents in manifests.items():
            target = self.root / path
            target.parent.mkdir(parents=True, exist_ok=True)
            target.write_text(contents)

    def snapshot(self):
        return {path: (self.root / path).read_bytes() for path in self.files}

    def test_manual_version_updates_all_components_and_check_is_read_only(self):
        # 수동 지정도 모든 플랫폼에 반영하고 다른 JSON 필드와 외부 의존성은 그대로 둔다.
        start_build = self.initial["build"]
        path = self.root / release.UNITY
        manifest = json.loads(path.read_text())
        manifest["nested"] = {"version": "12.34.56"}
        manifest["version"] = "0.10.0"
        path.write_text(json.dumps(dict(reversed(manifest.items()))))
        path = self.root / "android/native/Cargo.toml"
        path.write_text(path.read_text().replace('version = "0.1.0"', 'version = "0.9.10"'))
        lock_path = self.root / "Cargo.lock"
        with lock_path.open("a") as lock:
            lock.write('\n[[package]]\nname = "amm-runtime"\nversion = "1.0.0"\nsource = "registry+https://example.org"\n')
        before = self.snapshot()
        with self.assertRaisesRegex(ValueError, "동기화 필요"):
            release.reconcile(self.root, check=True)
        self.assertEqual(before, self.snapshot())
        self.assertEqual(release.sync(self.root, "0.10.0"), "0.10.0")
        self.assertEqual(release.reconcile(self.root, check=True), "0.10.0")
        for path in release.CRATES:
            data = tomllib.loads((self.root / path).read_text())
            self.assertEqual(data["package"]["version"], "0.10.0")
        lock = tomllib.loads((self.root / "Cargo.lock").read_text())["package"]
        old_deps = tomllib.loads(before["Cargo.lock"].decode())["package"]
        self.assertEqual([p for p in lock if "source" in p], [p for p in old_deps if "source" in p])
        self.assertEqual([p["version"] for p in lock if p["name"] in release.CRATES.values() and "source" not in p], ["0.10.0"] * 3)
        self.assertEqual(json.loads((self.root / release.UNITY).read_text()), manifest)
        unreal = json.loads((self.root / release.UNREAL).read_text())
        self.assertEqual((unreal["VersionName"], unreal["Version"]), ("0.10.0", start_build + 1))
        attrs = ElementTree.parse(self.root / release.ANDROID).getroot().attrib
        ns = "{http://schemas.android.com/apk/res/android}"
        self.assertEqual((attrs[ns + "versionName"], attrs[ns + "versionCode"]), ("0.10.0", str(start_build + 1)))

    def test_interrupted_sync_and_concurrent_retries_keep_one_build_number(self):
        # 기준 파일과 Android만 반영한 뒤 중단돼도 나머지가 같은 빌드로 복구돼야 한다.
        path = self.root / release.ANDROID
        new = "1.10.3"
        build = self.initial["build"] + 1
        (self.root / release.RELEASE).write_text(f'version = "{new}"\nbuild = {build}\n')
        xml = re.sub(r'android:versionName="[^"]+"', f'android:versionName="{new}"', path.read_text())
        path.write_text(re.sub(r'android:versionCode="[0-9]+"', f'android:versionCode="{build}"', xml))
        with ThreadPoolExecutor(max_workers=4) as pool:
            self.assertEqual(list(pool.map(release.sync, [self.root] * 4)), [new] * 4)
        self.assertEqual(tomllib.loads((self.root / release.RELEASE).read_text()), {"version": new, "build": build})
        with self.assertRaisesRegex(ValueError, "빌드 도중"):
            release.check(self.root, self.initial["version"])
        self.assertEqual(release.check(self.root, new), new)
        mtimes = {p: (self.root / p).stat().st_mtime_ns for p in self.files}
        release.sync(self.root)
        self.assertEqual(mtimes, {p: (self.root / p).stat().st_mtime_ns for p in self.files})

    def test_stray_component_version_cannot_advance_the_suite(self):
        before = self.snapshot()
        path = self.root / release.UNITY
        path.write_text(path.read_text().replace("0.1.0", "9.0.0"))
        self.assertEqual(release.sync(self.root), "0.1.0")
        self.assertEqual(release.check(self.root), "0.1.0")
        self.assertEqual(tomllib.loads((self.root / release.RELEASE).read_text()), self.initial)
        self.assertEqual(json.loads(path.read_bytes()), json.loads(before[release.UNITY]))

    def test_impact_of_multiple_changes(self):
        base = release.Release("2.7.9", 15)
        for added, migration, expected in (
            ([], [], "2.7.10"),
            (["AMR"], ["AMR"], "2.7.10"),
            (["AMM", "AMI", "AMM"], ["AMR"], "2.8.0"),
            (["AML"], [], "2.8.0"),
            (["AMI"], ["AMI", "AMM", "AML"], "3.0.0"),
        ):
            with self.subTest(added=added, migration=migration):
                self.assertEqual(release.next_release(base, added, migration),
                                 release.Release(expected, 16))
        with self.assertRaises(ValueError):
            release.next_release(base, ["AMX"])

    def test_merge_uses_target_branch_once_across_commits_and_retries(self):
        def git(*args):
            subprocess.run(["git", "-c", "user.name=Test", "-c", "user.email=test@localhost",
                            "-c", "commit.gpgsign=false", *args],
                           cwd=self.root, check=True, capture_output=True)

        git("init", "-b", "main")
        git("add", release.RELEASE)
        git("commit", "-m", "base")
        git("switch", "-c", "work")
        for n in range(3):
            git("commit", "--allow-empty", "-m", f"change {n}")
        before = self.snapshot()
        self.assertEqual(release.merge_plan(self.root, "main").version, "0.1.1")
        with self.assertRaises(ValueError):
            release.prepare_merge(self.root, base_ref="missing-branch")
        self.assertEqual(self.snapshot(), before)

        with ThreadPoolExecutor(max_workers=4) as pool:
            self.assertEqual(list(pool.map(release.prepare_merge, [self.root] * 4)), ["0.1.1"] * 4)
        # 머지 전에 확장이 더 들어와도 기준은 main의 0.1.0 / 15로 고정한다.
        self.assertEqual(release.prepare_merge(self.root, added=["AML", "AMM"]), "0.2.0")
        git("commit", "-am", "prepare release")
        self.assertEqual(release.prepare_merge(self.root, migration=["AMI"]), "1.0.0")
        self.assertEqual(release.sync(self.root), "1.0.0")
        self.assertEqual(release.check(self.root), "1.0.0")
        self.assertEqual(tomllib.loads((self.root / release.RELEASE).read_text())["build"], 16)
        self.assertEqual(release.prepare_merge(self.root, migration=["AMI"], requested="0.7.3"), "0.7.3")
        self.assertEqual(release.check(self.root), "0.7.3")
        self.assertEqual(tomllib.loads((self.root / release.RELEASE).read_text())["build"], 16)

    def test_explicit_override_can_reset_version_without_resetting_build(self):
        for _ in range(2):
            self.assertEqual(release.sync(self.root, "0.0.9"), "0.0.9")
            self.assertEqual(release.check(self.root), "0.0.9")
            self.assertEqual(tomllib.loads((self.root / release.RELEASE).read_text())["build"], 16)

    def test_invalid_versions_do_not_partially_write(self):
        before = self.snapshot()
        for request in ["1.01.0", "256.0.0", "1.2", "1.0.0-beta"]:
            with self.subTest(request=request), self.assertRaises(ValueError):
                release.sync(self.root, request)
            self.assertEqual(before, self.snapshot())
        with self.assertRaises(ValueError):
            release.next_release(release.Release("0.1.65535", 7))
        with self.assertRaises(ValueError):
            release.next_release(release.Release("0.1.0", 2_100_000_000))
