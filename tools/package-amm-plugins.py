#!/usr/bin/env python3
"""Turn one or more prepared AMM native bundles into installable engine packages."""
import argparse
from contextlib import ExitStack
import gzip
import json
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib
import zipfile

from release_version import check, sync
from amm_engine_targets import ALL, APPLE, TARGETS, asset_guid, godot_file, native_target, unity_file, unreal_files

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ROOT / "engines"
TEMPLATES = ENGINES / "packages"
SAMPLES = ENGINES / "Samples"
UNREAL = ENGINES / "unreal/Plugins/AmigoAudio"


def copy(source, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy2(source, dest)


def archive_file(bundle, name, dest):
    info = bundle.getinfo(name)
    dest.parent.mkdir(parents=True, exist_ok=True)
    with bundle.open(info) as source, dest.open("wb") as output:
        shutil.copyfileobj(source, output)
    dest.chmod(0o755 if info.external_attr >> 16 & 0o111 else 0o644)


def native_asset(bundle, path, dest):
    name = "engines/" + path.as_posix()
    if path.suffix != ".xcframework":
        archive_file(bundle, name, dest)
        return
    bundle.getinfo(name + "/Info.plist")
    for item in bundle.infolist():
        if item.is_dir() or not item.filename.startswith(name + "/"):
            continue
        relative = PurePosixPath(item.filename[len(name) + 1:])
        if relative.is_absolute() or ".." in relative.parts or "\\" in item.filename or ":" in item.filename:
            raise ValueError(f"Invalid XCFramework member: {item.filename}")
        archive_file(bundle, item.filename, dest / relative)


def targets_by_engine(bundles, version):
    result = {name: {} for name in ALL}
    header = (ROOT / "runtime/include/amm.h").read_bytes().splitlines()
    for bundle in bundles:
        if bundle.read("include/amm.h").splitlines() != header:
            raise ValueError(f"C ABI header differs from the checkout: {bundle.filename}")
        # 내부 시제품도 0.1.0을 사용한 적이 있어 공개 릴리스 표식과 컴파일용 매니페스트를 함께 확인한다.
        if not {"release.toml", "runtime/Cargo.toml"}.issubset(bundle.namelist()):
            raise ValueError(f"Missing release metadata in {bundle.filename}; rebuild this native kit")
        release = tomllib.loads(bundle.read("release.toml").decode())
        native = tomllib.loads(bundle.read("runtime/Cargo.toml").decode())["package"]["version"]
        if release["version"] != version or native != version:
            raise ValueError(f"Expected runtime {version}, found {release['version']} / {native} in {bundle.filename}")
        # 같은 0.1.0이라도 이전 hound 포함 번들을 새 고지로 재포장하지 않는다.
        if bundle.read("runtime/Cargo.toml").splitlines() != (ROOT / "runtime/Cargo.toml").read_bytes().splitlines():
            raise ValueError(f"Runtime manifest differs from this checkout. Rebuild {bundle.filename}")
        notice = "licenses/amm-runtime.txt"
        if notice not in bundle.namelist() or bundle.read(notice).splitlines() != (ROOT / "assets" / notice).read_bytes().splitlines():
            raise ValueError(f"Runtime notices missing or outdated. Rebuild {bundle.filename}")
        lines = bundle.read("platforms.txt").decode().splitlines()
        if not lines:
            raise ValueError(f"Empty platform list: {bundle.filename}")
        for line in lines:
            name, *engines = line.split()
            target = TARGETS[name]
            if not engines or not set(engines).issubset(target.engines):
                raise ValueError(f"Invalid platform selection: {line}")
            for engine in engines:
                if target in result[engine]:
                    raise ValueError(f"Two inputs supply {engine}/{name}. Select one build for this pair.")
                result[engine][target] = bundle
    return result


def godot_package(dest, targets):
    root = dest / "addons/amm"
    addon = ENGINES / "godot/addons/amm"
    paths = set()
    for target, bundle in targets.items():
        for variant in ("debug", "release"):
            path = godot_file(target, variant)
            relative = path.relative_to("godot")
            native_asset(bundle, path, dest / relative)
            paths.add("res://" + relative.as_posix())
    lines = []
    for line in (addon / "amm.gdextension").read_text().splitlines():
        if '"res://' in line:
            uri = line.split('"')[1]
            if uri not in paths:
                continue
            paths.remove(uri)
        lines.append(line)
    if paths:
        raise ValueError(f"Missing GDExtension mappings for {sorted(paths)}")
    (root / "amm.gdextension").write_text("\n".join(lines) + "\n")
    for name in ("amm.gdextension.uid", "amm_audio_player.gd", "amm_audio_player.gd.uid"):
        copy(addon / name, root / name)
    archive_file(next(iter(targets.values())), "licenses/godot-cpp.txt", root / "licenses/godot-cpp.txt")
    return root


def unity_meta_files(root):
    # UPM assets are read-only. Give assets and folders stable GUIDs before import.
    for entry in sorted(root.rglob("*")):
        relative = entry.relative_to(root)
        meta = entry.with_name(entry.name + ".meta")
        if entry.suffix == ".meta" or entry.name.endswith("~") or meta.exists():
            continue
        if any(parent.suffix == ".xcframework" for parent in relative.parents):
            continue
        # UPM에서 샘플을 가져올 때와 Assets 패키지 설치 시 같은 씬 참조를 사용한다.
        key = Path("Packages/com.amigo.audio") / relative
        if relative.parent == Path("Samples~/DiscoShark"):
            key = Path("AmigoAudio/Samples") / entry.name
        guid = asset_guid(key)
        if entry.suffix == ".cs":
            meta.write_text(f"fileFormatVersion: 2\nguid: {guid}\n")
            continue
        importer = {".asmdef": "AssemblyDefinitionImporter", ".bytes": "TextScriptImporter",
                    ".txt": "TextScriptImporter", ".json": "PackageManifestImporter"}.get(entry.suffix, "DefaultImporter")
        folder = "folderAsset: yes\n" if entry.is_dir() else ""
        meta.write_text(f"fileFormatVersion: 2\nguid: {guid}\n{folder}{importer}:\n  externalObjects: {{}}\n  userData:\n")


def unity_package(dest, targets, version):
    root = dest / "package"
    # 런타임을 먼저 구성하고 배포용 씬만 별도로 추가한다.
    for name in ("package.json", "Runtime/Amigo.Audio.asmdef"):
        copy(TEMPLATES / "unity" / name, root / name)
    # UPM and UnrealBuildTool consume standard JSON manifests.
    manifest = json.loads((root / "package.json").read_bytes())
    if manifest["version"] != version:
        raise ValueError("Unity package.json version differs from amm-runtime")
    assets = ENGINES / "unity/Assets"
    bindings = [(assets / "Amigo/AmmPlayer.cs", root / "Runtime/AmmPlayer.cs")]
    # 지원 대상이 없는 에디터 후처리 코드는 스토어 배포본에서 제외한다.
    if any(target.os in APPLE - {"macos"} for target in targets):
        copy(TEMPLATES / "unity/Editor/Amigo.Audio.Editor.asmdef", root / "Editor/Amigo.Audio.Editor.asmdef")
        bindings.append((assets / "Amigo/Editor/AmmAppleBuild.cs", root / "Editor/AmmAppleBuild.cs"))
    if any(target.os == "web" for target in targets):
        bindings.append((assets / "Plugins/WebGL/AmmAudio.jslib", root / "Runtime/Plugins/WebGL/AmmAudio.jslib"))
    for source, target_path in bindings:
        copy(source, target_path)
        copy(source.with_name(source.name + ".meta"), target_path.with_name(target_path.name + ".meta"))
    for target, bundle in targets.items():
        path = unity_file(target)
        target_path = root / "Runtime" / path.relative_to("unity/Assets")
        native_asset(bundle, path, target_path)
        archive_file(bundle, "engines/" + path.as_posix() + ".meta", target_path.with_name(target_path.name + ".meta"))
    return root


def unreal_editor_module(root, engine, targets):
    host = native_target()
    if host not in {t.name for t in targets}:
        raise ValueError(f"No {host} runtime supplied for the requested Unreal Editor module")
    platform = {"linux-x86_64": "Linux", "linux-arm64": "LinuxArm64", "windows-x86_64": "Win64",
                "windows-arm64": "Win64", "macos": "Mac"}[host]
    folder = Path("Binaries") / platform
    name = "UnrealEditor.modules"
    build_id = json.loads((engine / "Engine" / folder / name).read_bytes())["BuildId"]
    manifest = json.loads((UNREAL / folder / name).read_bytes())
    if not build_id or manifest["BuildId"] != build_id or set(manifest["Modules"]) != {"AmigoAudio"}:
        raise ValueError("The plugin module must be built with the selected Unreal Editor")
    binary = manifest["Modules"]["AmigoAudio"]
    if Path(binary).name != binary:
        raise ValueError(f"Unexpected Unreal Editor module filename: {binary}")
    for filename in (name, binary):
        copy(UNREAL / folder / filename, root / folder / filename)
    if host.startswith("windows-"):
        copy(root / "ThirdParty/AMM" / host / "amm_runtime.dll", root / folder / "amm_runtime.dll")
    version = json.loads((engine / "Engine/Build/Build.version").read_bytes())
    release = ".".join(str(version[k]) for k in ("MajorVersion", "MinorVersion", "PatchVersion"))
    (root / "editor-build.txt").write_text(f"Unreal Editor {release}\nPlatform {host}\nBuild ID {build_id}\n")


def unreal_package(dest, targets, editor, version):
    root = dest / "AmigoAudio"
    shutil.copytree(UNREAL / "Source", root / "Source")
    platforms = {"linux-x86_64": "Linux", "linux-arm64": "LinuxArm64", "macos": "Mac", "ios": "IOS", "tvos": "TVOS",
                 "android-arm64": "Android", "android-x86_64": "Android", "windows-arm64": "Win64", "windows-x86_64": "Win64"}
    descriptor = json.loads((UNREAL / "AmigoAudio.uplugin").read_bytes())
    if descriptor["VersionName"] != version:
        raise ValueError("Unreal descriptor version differs from amm-runtime")
    included = set()
    for target, bundle in targets.items():
        included.add(platforms[target.name])
        for path in unreal_files(target):
            native_asset(bundle, path, root / path.relative_to("unreal/Plugins/AmigoAudio"))
    descriptor["SupportedTargetPlatforms"] = [p for p in descriptor["SupportedTargetPlatforms"] if p in included]
    (root / "AmigoAudio.uplugin").write_text(json.dumps(descriptor, indent=2) + "\n")
    copy(ROOT / "runtime/include/amm.h", root / "ThirdParty/AMM/amm.h")
    if editor:
        unreal_editor_module(root, editor, targets)
    return root


def add_demo(root, engine):
    # 프로젝트의 임의 예제나 사용자 음원이 포함되지 않도록 파일명을 지정한다.
    copy(SAMPLES / "README.md", root / "Samples.md")
    with (root / "README.md").open("a") as readme:
        readme.write("\n## Disco Shark\n\n[Play the demo / 데모 실행 방법](Samples.md)\n")
    if engine == "godot":
        dest = root / "Samples"
        sources = ["DiscoShark.gd", "DiscoShark.gd.uid", "DiscoShark.tscn"]
    elif engine == "unity":
        dest = root / "Samples~/DiscoShark"
        sources = ["Amigo.Audio.DiscoShark.asmdef", "DiscoShark.cs", "DiscoShark.unity"]
        path = root / "package.json"
        manifest = json.loads(path.read_bytes())
        manifest["dependencies"]["com.unity.modules.imgui"] = "1.0.0"
        manifest["dependencies"]["com.unity.modules.imageconversion"] = "1.0.0"
        manifest["samples"] = [{"displayName": "Disco Shark", "path": "Samples~/DiscoShark",
                                "description": "Play Disco Shark with synchronized visuals and bilingual karaoke lyrics."}]
        path.write_text(json.dumps(manifest, indent=2) + "\n")
    else:
        dest = root / "Content/Samples"
        sources = ["DiscoShark.umap"]
        for name in ("DiscoStage.cpp", "DiscoStage.h"):
            copy(SAMPLES / engine / name, root / "Source/AmigoAudio/Private" / name)
        copy(SAMPLES / engine / "Icon128.png", root / "Resources/Icon128.png")
        (root / "Config").mkdir(exist_ok=True)
        (root / "Config/FilterPlugin.ini").write_text(
            "[FilterPlugin]\n/ThirdParty/...\n/licenses/...\n/Content/Samples/...\n"
            "/README.md\n/Samples.md\n/Third-Party Notices.txt\n/platforms.txt\n")
    for name in sources:
        copy(SAMPLES / engine / name, dest / name)
    for name in ("DiscoLyrics.bytes",
                 "ArcadeBand.ami", "DiscoShark.amm", "DiscoShark.bytes", "DiscoShark.txt"):
        suffix = ".bytes" if engine == "unity" and name.endswith((".amm", ".ami")) else ""
        copy(SAMPLES / name, dest / (name + suffix))


# 설치용 복사본에서만 DWARF를 제거한다. 원본 링크 심볼과 재사용할 빌드 키트는 보존한다.
def prepare_store_binaries(layout):
    for path in layout.rglob("*"):
        if not path.is_file() or path.suffix.lower() not in {".so", ".a", ".dll", ".lib", ".wasm", ".dylib"}:
            continue
        if path.suffix == ".a" and "ThirdParty" in path.parts:
            with path.open("rb") as src:
                archive = src.read(8) == b"!<arch>\n"
            if archive:
                subprocess.run(["llvm-strip", "--strip-debug", str(path)], check=True)
        data = path.read_bytes()
        # 교차 컴파일한 키트도 최종 조립하는 호스트와 무관하게 검사한다.
        # LLVM 배포본에 들어 있는 공개 CI 빌드 경로만 예외로 한다.
        if re.search(rb"/(?!home/runner/work/llvm-mingw/llvm-mingw/llvm-project/)(?:home|media|Users)/[^/\x00]+/|[A-Za-z]:[\\/]Users[\\/]", data):
            raise ValueError(f"Build host path in {path.relative_to(layout)}")
        if data.startswith(b"\x7fELF"):
            versions = re.findall(rb"GLIBC_(\d+)\.(\d+)", data)
            if any((int(major), int(minor)) > (2, 31) for major, minor in versions):
                raise ValueError(f"GLIBC newer than 2.31 in {path.relative_to(layout)}")


def store_package(engine, layout, root, version, unity_editor):
    # 엔진마다 하나만 만든다. 같은 파일을 스토어 준비와 직접 설치에 사용한다.
    scratch = layout.parent
    if engine == "unreal":
        output = scratch / f"AmigoAudio-Fab-{version}.zip"
    elif engine == "godot":
        output = scratch / f"AmigoAudio-Godot-{version}.zip"
        # 저장소용 문서는 Git 아카이브로 받을 때 프로젝트에 덮어쓰지 않는다.
        copy(ROOT / "LICENSE", layout / "LICENSE.md")
        copy(ROOT / "assets/amigo-player.png", layout / "icon.png")
        (layout / "README.md").write_text(
            "# Amigo Audio for Godot\n\nCopy only the `addons/amm` folder into your project. "
            "Restart the editor and play [Disco Shark](addons/amm/Samples.md).\n\n"
            "기존 프로젝트에는 `addons/amm` 폴더만 복사하세요. "
            "[사용법과 API](addons/amm/README.md)\n")
        (layout / ".gitignore").write_text(".godot/\n")
        (layout / ".gitattributes").write_text("/* export-ignore\n/addons !export-ignore\n")
    else:
        layout = scratch / "unity-store"
        dest = layout / "Assets/AmigoAudio"
        for path in root.iterdir():
            if path.name in ("package.json", "package.json.meta"):
                continue
            if path.name == "Samples~":
                shutil.copytree(path / "DiscoShark", dest / "Samples")
                continue
            target = dest / path.name
            if path.is_dir():
                shutil.copytree(path, target)
            else:
                copy(path, target)
        unity_meta_files(layout / "Assets")
        if unity_editor:
            output = scratch / f"AmigoAudio-{version}.unitypackage"
            copy(ENGINES / "unity/ProjectSettings/ProjectVersion.txt", layout / "ProjectSettings/ProjectVersion.txt")
            (layout / "Packages").mkdir()
            manifest = json.loads((root / "package.json").read_bytes())
            (layout / "Packages/manifest.json").write_text(json.dumps({"dependencies": manifest["dependencies"]}))
            # 새 프로젝트의 Assets/AmigoAudio만 내보내므로 기존 게임 설정은 포함되지 않는다.
            subprocess.run([unity_editor, "-batchmode", "-nographics", "-quit", "-projectPath", layout.resolve(),
                            "-exportPackage", "Assets/AmigoAudio", output.resolve()], check=True)
            if not output.is_file():
                raise ValueError("Unity did not export AmigoAudio. Check the Unity Editor log.")
            return output
        output = scratch / f"AmigoAudio-Unity-Assets-{version}.zip"
    write_archive(layout, output)
    return output


def write_archive(layout, output):
    files = sorted(p for p in layout.rglob("*") if p.is_file())
    if output.suffix == ".tgz":
        with output.open("wb") as stream, gzip.GzipFile(filename="", fileobj=stream, mode="wb", compresslevel=6, mtime=0) as gz:
            with tarfile.open(fileobj=gz, mode="w|") as tar:
                for path in files:
                    info = tarfile.TarInfo(path.relative_to(layout).as_posix())
                    info.size, info.mode = path.stat().st_size, path.stat().st_mode & 0o755
                    with path.open("rb") as data:
                        tar.addfile(info, data)
    else:
        with zipfile.ZipFile(output, "w") as archive:
            for path in files:
                info = zipfile.ZipInfo.from_file(path, path.relative_to(layout))
                info.date_time, info.compress_type = (1980, 1, 1, 0, 0, 0), zipfile.ZIP_DEFLATED
                info.create_system = 3
                info.external_attr = (0o100755 if path.stat().st_mode & 0o111 else 0o100644) << 16
                with path.open("rb") as source, archive.open(info, "w", force_zip64=info.file_size >= zipfile.ZIP64_LIMIT) as target:
                    shutil.copyfileobj(source, target)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bundles", type=Path, nargs="*", default=[ROOT / "dist/amigo-engine-runtimes.zip"])
    parser.add_argument("--output-dir", type=Path, default=ROOT / "dist")
    parser.add_argument("--unreal-editor", type=Path, help="include this engine build's precompiled local AmigoAudio editor module")
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--runtime-only", action="store_true", help="omit the demo song, bank and scene")
    mode.add_argument("--stores", action="store_true", help="produce one dual-use distribution per engine")
    parser.add_argument("--unity-editor", type=Path, help="with --stores export .unitypackage instead of an Assets ZIP")
    args = parser.parse_args()
    if args.unity_editor and not args.stores:
        parser.error("--unity-editor requires --stores")
    if args.unreal_editor and not args.runtime_only:
        parser.error("The local prebuilt editor module excludes Disco Shark. Use --runtime-only with --unreal-editor.")
    version = sync(ROOT)
    args.output_dir.mkdir(parents=True, exist_ok=True)
    names = {"godot": f"amigo-godot-addon-{version}.zip", "unity": f"com.amigo.audio-{version}.tgz",
             "unreal": f"AmigoAudio-Unreal-{version}.zip"}
    with ExitStack() as stack, tempfile.TemporaryDirectory(dir=args.output_dir, prefix="amigo-stage-") as tmp:
        targets = targets_by_engine([stack.enter_context(zipfile.ZipFile(path)) for path in args.bundles], version)
        scratch = Path(tmp)
        products = []
        for engine, selected in targets.items():
            if not selected:
                continue
            layout = scratch / engine
            if engine == "unreal":
                root = unreal_package(layout, selected, args.unreal_editor, version)
            elif engine == "godot":
                root = godot_package(layout, selected)
                (root / "VERSION").write_text(version + "\n")
            else:
                root = unity_package(layout, selected, version)
            copy(TEMPLATES / engine / "README.md", root / "README.md")
            copy(ROOT / "LICENSE", root / "licenses/Amigo-MIT.txt")
            copy(TEMPLATES / "LLVM-LICENSE.txt", root / "licenses/LLVM-LICENSE.txt")
            for notice in ("amm-runtime.txt", "FluidR3.txt", "libFLAC.txt", "unicode-segmentation-MIT.txt"):
                archive_file(next(iter(selected.values())), "licenses/" + notice, root / "licenses" / notice)
            (root / "platforms.txt").write_text("".join(t.name + "\n" for t in TARGETS.values() if t in selected))
            copy(TEMPLATES / "Third-Party Notices.txt", root / "Third-Party Notices.txt")
            if not args.runtime_only:
                add_demo(root, engine)
            if engine == "unity":
                unity_meta_files(root)
            if args.stores:
                prepare_store_binaries(layout)
                package = store_package(engine, layout, root, version, args.unity_editor)
            else:
                package = scratch / names[engine]
                write_archive(layout, package)
            products.append(package)
        check(ROOT, version)
        for package in products:
            output = args.output_dir / package.name
            package.replace(output)
            print(output)


if __name__ == "__main__":
    try:
        main()
    except (KeyError, OSError, ValueError, zipfile.BadZipFile) as error:
        sys.exit(str(error))
