"""Exercise installable layouts and cross-machine bundle merging with small fixtures."""
import hashlib
import json
import os
import runpy
import shutil
from pathlib import Path
import subprocess
import sys
import tarfile
import tomllib
from tempfile import TemporaryDirectory
from unittest.mock import patch
import unittest
import zipfile

ROOT = Path(__file__).resolve().parents[2]
PACK = ROOT / "tools/package-amm-plugins.py"


class PluginPackages(unittest.TestCase):
    def test_apple_deployment_targets(self):
        # 다른 SDK용 환경 변수가 설정된 Mac에서도 매 빌드마다 해당 타깃의 하한만 전달한다.
        keys = {"macos": "MACOSX_DEPLOYMENT_TARGET", "ios": "IPHONEOS_DEPLOYMENT_TARGET",
                "tvos": "TVOS_DEPLOYMENT_TARGET", "visionos": "XROS_DEPLOYMENT_TARGET"}
        with patch.object(sys, "path", [str(ROOT / "tools"), *sys.path]):
            prepare = runpy.run_path(str(ROOT / "tools/prepare-amm-engines.py"))
        with patch.dict(os.environ, dict.fromkeys(keys.values(), "99.0")):
            for name, key in keys.items():
                with self.subTest(platform=name):
                    env = prepare["apple_environment"](prepare["TARGETS"][name])
                    minimum = "2.0" if name == "visionos" else "15.0"
                    self.assertEqual({k: env[k] for k in keys.values() if k in env}, {key: minimum})
                    self.assertEqual(env["AMIGO_APPLE_MIN_OS"], minimum)
                    self.assertTrue(Path(env["CMAKE_TOOLCHAIN_FILE"]).is_file())
                    self.assertEqual(os.environ[key], "99.0")

    def setUp(self):
        temp = TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.output = self.root / "dist"

    def bundle(self, name, target, members, release=True, manifest=None, notices=True):
        path = self.root / name
        with zipfile.ZipFile(path, "w") as archive:
            if release is True:
                archive.write(ROOT / "release.toml", "release.toml")
            elif release:
                archive.writestr("release.toml", release)
            archive.write(ROOT / "runtime/include/amm.h", "include/amm.h")
            archive.writestr("runtime/Cargo.toml", manifest or (ROOT / "runtime/Cargo.toml").read_bytes())
            archive.writestr("platforms.txt", target + "\n")
            if notices:
                archive.write(ROOT / "assets/licenses/amm-runtime.txt", "licenses/amm-runtime.txt")
            archive.writestr("licenses/FluidR3.txt", "FluidR3 notice")
            archive.writestr("licenses/libFLAC.txt", "libFLAC notice")
            archive.write(ROOT / "assets/licenses/unicode-segmentation-MIT.txt", "licenses/unicode-segmentation-MIT.txt")
            archive.writestr("licenses/godot-cpp.txt", "godot-cpp notice")
            for member, data in members.items():
                archive.writestr("engines/" + member, data)
        return path

    def pack(self, *inputs):
        return subprocess.run([sys.executable, PACK, "--output-dir", self.output, *inputs],
                              capture_output=True, text=True)

    def assert_runtime_only(self, paths):
        # Unity는 악기와 곡을 .bytes 리소스로 포장하기도 한다.
        for name in paths:
            self.assertNotRegex(name.lower(), r"/(samples~?|examples|demo)/|first[-_]?light|/demo\.|\.(amm|ami|aml|amr|bytes|tscn|unity)(\.meta)?$")
        self.assertTrue(any(name.endswith("/licenses/amm-runtime.txt") for name in paths))
        self.assertTrue(any(name.endswith("/licenses/Amigo-MIT.txt") for name in paths))

    def test_store_rejects_build_paths_and_new_glibc(self):
        lib = "unity/Assets/Plugins/x86_64/libamm_runtime.so"
        for bad, message in [(b"/home/builder/repo", "Build host path"),
                             (b"\x7fELF GLIBC_2.43", "GLIBC newer")]:
            kit = self.bundle("bad.zip", "linux-x86_64 unity", {lib: bad, lib + ".meta": b"native"})
            result = self.pack("--stores", kit)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(message, result.stderr)

    def test_local_demo_never_enters_native_kit(self):
        # 실제 패키징 명령을 임시 작업 공간에서 실행한다. 로컬 데모를 켜도 번들은 동일해야 한다.
        for name in ("tools/prepare-amm-engines.py", "tools/release_version.py", "tools/amm_engine_targets.py",
                     "release.toml", "Cargo.toml", "Cargo.lock", "runtime/Cargo.toml", "runtime/include/amm.h",
                     "android/AndroidManifest.xml", "android/native/Cargo.toml", "engines/packages/unity/package.json",
                     "engines/unreal/Plugins/AmigoAudio/AmigoAudio.uplugin", "assets/FluidR3-LICENSE.txt",
                     "assets/licenses/amm-runtime.txt", "assets/libFLAC-LICENSE.txt", "assets/licenses/unicode-segmentation-MIT.txt"):
            destination = self.root / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(ROOT / name, destination)
        version = tomllib.loads((self.root / "release.toml").read_text())["version"]
        stamp = self.root / "build/amm-engines/linux-x86_64/unreal.version"
        stamp.parent.mkdir(parents=True)
        digest = hashlib.sha256((self.root / "runtime/Cargo.toml").read_bytes() +
                                (self.root / "assets/licenses/amm-runtime.txt").read_bytes()).hexdigest()
        stamp.write_text(f"{version} {digest}")
        library = "engines/unreal/Plugins/AmigoAudio/ThirdParty/AMM/linux-x86_64/libamm_runtime.a"
        (self.root / library).parent.mkdir(parents=True)
        (self.root / library).write_bytes(b"native")
        kit = self.root / "native.zip"
        args = [sys.executable, "tools/prepare-amm-engines.py", "--engine", "unreal",
                "--target", "linux-x86_64", "--pack-only", "--bundle", kit]
        subprocess.run(args, cwd=self.root, check=True, capture_output=True)
        demo = self.root / "engines/unreal/Content/Music/first-light.amm"
        self.assertFalse(demo.exists())
        with zipfile.ZipFile(kit) as archive:
            files = set(archive.namelist())
            self.assertEqual({p for p in files if p.startswith("engines/")},
                             {library, "engines/unreal/Plugins/AmigoAudio/ThirdParty/AMM/amm.h"})
        (self.root / "examples").mkdir()
        (self.root / "examples/first-light.amm").write_bytes(b"demo")
        subprocess.run([*args, "--prepare-demos"], cwd=self.root, check=True, capture_output=True)
        self.assertEqual(demo.read_bytes(), b"demo")
        with zipfile.ZipFile(kit) as archive:
            self.assertEqual(set(archive.namelist()), files)

    def test_merge_and_install_layouts(self):
        godot = "godot/addons/amm/bin/linux-x86_64/"
        unity = "unity/Assets/Plugins/AmigoNative/visionos/amm_runtime.xcframework"
        unreal = "unreal/Plugins/AmigoAudio/ThirdParty/AMM/linux-x86_64/libamm_runtime.a"
        desktop = self.bundle("desktop.zip", "linux-x86_64 godot unreal", {
            godot + "amm_godot.so": b"release", godot + "debug/amm_godot.so": b"debug", unreal: b"linux",
        })
        apple = self.bundle("apple.zip", "visionos unity", {
            unity + "/Info.plist": b"plist", unity + "/xros-arm64/libamm_runtime.a": b"device",
            unity + "/xros-arm64-simulator/libamm_runtime.a": b"simulator", unity + ".meta": b"plugin importer",
        })
        windows = self.bundle("win.zip", "windows-arm64 unreal", {
            "unreal/Plugins/AmigoAudio/ThirdParty/AMM/windows-arm64/amm_runtime.dll": b"dll",
            "unreal/Plugins/AmigoAudio/ThirdParty/AMM/windows-arm64/amm_runtime.lib": b"lib",
        })
        result = self.pack("--runtime-only", desktop, apple, windows)
        self.assertEqual(result.returncode, 0, result.stderr)
        with zipfile.ZipFile(next(self.output.glob("*godot*.zip"))) as archive:
            self.assertTrue(all(path.startswith("addons/amm/") for path in archive.namelist()))
            self.assert_runtime_only(archive.namelist())
            self.assertIn("addons/amm/amm_audio_player.gd", archive.namelist())
            version = tomllib.loads((ROOT / "release.toml").read_text())["version"]
            self.assertEqual(archive.read("addons/amm/VERSION").decode().strip(), version)
            descriptor = archive.read("addons/amm/amm.gdextension").decode()
            libraries = [line.split('"')[1] for line in descriptor.splitlines() if 'res://' in line]
            self.assertEqual(sorted(archive.read(uri.removeprefix("res://")) for uri in libraries), [b"debug", b"release"])
        with tarfile.open(next(self.output.glob("*.tgz"))) as archive:
            paths = set(archive.getnames())
            self.assertTrue(all(path.startswith("package/") for path in paths))
            self.assertIn("package/licenses/unicode-segmentation-MIT.txt", paths)
            manifest = json.load(archive.extractfile("package/package.json"))
            self.assert_runtime_only(paths)
            self.assertNotIn("samples", manifest)
            self.assertEqual(set(manifest["dependencies"]), {"com.unity.modules.audio"})
            prefix = "package/Runtime/Plugins/AmigoNative/visionos/amm_runtime.xcframework"
            self.assertEqual(archive.extractfile(prefix + ".meta").read(), b"plugin importer")
            self.assertIn(prefix + "/xros-arm64-simulator/libamm_runtime.a", paths)
            self.assertIn(prefix + "/xros-arm64/libamm_runtime.a", paths)
            self.assertFalse(any(p.startswith(prefix + "/") and p.endswith(".meta") for p in paths))
            self.assertTrue({"package/Runtime/AmmPlayer.cs", "package/Runtime/AmmPlayer.cs.meta",
                             "package/Runtime/Amigo.Audio.asmdef"} <= paths)
        with zipfile.ZipFile(next(self.output.glob("*Unreal*.zip"))) as archive:
            self.assertTrue(all(path.startswith("AmigoAudio/") for path in archive.namelist()))
            descriptor = json.loads(archive.read("AmigoAudio/AmigoAudio.uplugin"))
            self.assertEqual(set(descriptor["SupportedTargetPlatforms"]), {"Linux", "Win64"})
            self.assertEqual(set(archive.read("AmigoAudio/platforms.txt").splitlines()), {b"windows-arm64", b"linux-x86_64"})
            self.assert_runtime_only(archive.namelist())
            for name in archive.namelist():
                if "/Source/" in name:
                    self.assertNotIn(b"first-light", archive.read(name).lower())

    def test_one_shared_distribution_per_engine(self):
        godot = "godot/addons/amm/bin/linux-x86_64/"
        unity = "unity/Assets/Plugins/x86_64/libamm_runtime.so"
        unreal = "unreal/Plugins/AmigoAudio/ThirdParty/AMM/linux-x86_64/libamm_runtime.a"
        bundle = self.bundle("linux.zip", "linux-x86_64 godot unity unreal", {
            godot + "amm_godot.so": b"release", godot + "debug/amm_godot.so": b"debug",
            unity: b"so", unity + ".meta": b"native", unreal: b"a",
        })
        result = self.pack("--stores", bundle)
        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertEqual(len(list(self.output.iterdir())), 3)
        for tag, folder, scene in [
            ("Godot", "addons/amm/Samples/", "DiscoShark.tscn"),
            ("Unity", "Assets/AmigoAudio/Samples/", "DiscoShark.unity"),
            ("Fab", "AmigoAudio/Content/Samples/", "DiscoShark.umap"),
        ]:
            with self.subTest(engine=tag), zipfile.ZipFile(next(self.output.glob(f"*{tag}*.zip"))) as z:
                self.assertIn(folder + scene, z.namelist())
                self.assertFalse(any("Orbit" in path for path in z.namelist()))
                self.assertEqual([x for x in z.namelist() if x.endswith((".amm",".amm.bytes"))],
                                 [folder + ("DiscoShark.amm.bytes" if tag == "Unity" else "DiscoShark.amm")])
                self.assertFalse(any("hound-" in path for path in z.namelist()))
                self.assertFalse(any("first-light" in path for path in z.namelist()))
                for name in ("DiscoLyrics.bytes",
                             "ArcadeBand.ami", "DiscoShark.amm", "DiscoShark.bytes", "DiscoShark.txt"):
                    dest = name + ".bytes" if tag == "Unity" and name.endswith((".amm", ".ami")) else name
                    self.assertEqual(z.read(folder + dest), (ROOT / "engines/Samples" / name).read_bytes())
                if tag == "Unity":
                    for asset in ("DiscoShark.cs", "DiscoLyrics.bytes",
                                  "ArcadeBand.ami.bytes", "DiscoShark.amm.bytes", "DiscoShark.bytes"):
                        guid = z.read(folder + asset + ".meta").splitlines()[1].split()[1]
                        self.assertIn(guid, z.read(folder + scene))
                    self.assertNotIn("Assets/AmigoAudio/package.json", z.namelist())
                elif tag == "Fab":
                    self.assertIn("AmigoAudio/Source/AmigoAudio/Private/DiscoStage.cpp", z.namelist())
                    self.assertIn("AmigoAudio/Config/FilterPlugin.ini", z.namelist())
                else:
                    self.assertIn("LICENSE.md", z.namelist())
        result = self.pack(bundle)
        self.assertEqual(result.returncode, 0, result.stderr)
        with tarfile.open(next(self.output.glob("*.tgz"))) as z:
            manifest = json.load(z.extractfile("package/package.json"))
            self.assertIn("com.unity.modules.imgui", manifest["dependencies"])
            folder = "package/" + manifest["samples"][0]["path"]
            self.assertIn(folder + "/DiscoShark.unity", z.getnames())
            self.assertIn(folder + "/ArcadeBand.ami.bytes.meta", z.getnames())
            self.assertIn(folder + "/DiscoShark.amm.bytes.meta", z.getnames())

    def test_native_kit_without_runtime_notices_is_rejected(self):
        kit = self.bundle("no-notices.zip", "linux-x86_64", {}, notices=False)
        result = self.pack(kit)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Runtime notices missing", result.stderr)

    def test_same_version_cannot_relabel_older_dependencies(self):
        old = (ROOT / "runtime/Cargo.toml").read_text() + '\nhound = "3.5"\n'
        result = self.pack(self.bundle("old.zip", "linux-x86_64 unity", {}, manifest=old))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Runtime manifest differs", result.stderr)

    def test_old_and_unmarked_runtime_kits_are_rejected(self):
        for marker, message in [(False, "Missing release metadata"), ('version = "0.0.0"', "Expected runtime")]:
            kit = self.bundle("stale.zip", "linux-x86_64 godot", {}, release=marker)
            result = self.pack(kit)
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(message, result.stderr)
            self.assertEqual(list(self.output.iterdir()), [])

    def test_incomplete_and_overlapping_inputs_do_not_publish(self):
        bad = self.bundle("missing.zip", "windows-arm64 unreal", {})
        missing = self.pack(bad)
        self.assertNotEqual(missing.returncode, 0)
        self.assertIn("amm_runtime.dll", missing.stderr)
        overlap = self.pack(bad, bad)
        self.assertNotEqual(overlap.returncode, 0)
        self.assertIn("Two inputs supply unreal/windows-arm64", overlap.stderr)
        self.assertEqual(list(self.output.iterdir()), [])


if __name__ == "__main__":
    unittest.main()
