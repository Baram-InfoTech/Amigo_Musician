#!/usr/bin/env python3
"""Build AMM playback runtimes for engine plugins. Local demos are opt-in."""
import argparse
import hashlib
import os
from pathlib import Path
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import zipfile

from release_version import check, sync
from amm_engine_targets import (ALL, ANDROID_ABI, APPLE, PROCESSOR, TARGETS, asset_guid,
                               godot_file, native_target, triples_for, unity_file, unity_meta, unreal_files)

ROOT = Path(__file__).resolve().parents[1]
ENGINES = ROOT / "engines"
BUILD = ROOT / "build/amm-engines"
GODOT = ENGINES / "godot"
GODOT_EXTENSION_LIST = Path("godot/.godot/extension_list.cfg")
GODOT_EXTENSION = "res://addons/amm/amm.gdextension\n"
SONGS = {"godot": "godot", "unity": "unity/Assets/StreamingAssets", "unreal": "unreal/Content/Music"}
HEADER = Path("unreal/Plugins/AmigoAudio/ThirdParty/AMM/amm.h")


def run(*args, env=None):
    subprocess.run([str(arg) for arg in args], cwd=ROOT, env=env, check=True)


def install(source, dest):
    dest.parent.mkdir(parents=True, exist_ok=True)
    if source.is_dir():
        shutil.copytree(source, dest, dirs_exist_ok=True)
    else:
        shutil.copy2(source, dest)


def require(command):
    executable = shutil.which(str(command))
    if not executable:
        raise ValueError(f"Missing tool: {command}")
    return Path(executable).absolute()


def toolchain(target, trip, args):
    env = os.environ.copy()
    key = trip.replace("-", "_")
    cmake = []
    cc = cxx = ar = None
    if target.os == "android":
        ndk = args.ndk or env.get("ANDROID_NDK_HOME") or env.get("ANDROID_NDK_ROOT")
        if not ndk:
            raise ValueError("Set ANDROID_NDK_HOME or pass --ndk (Android NDK r27+).")
        ndk = Path(ndk).resolve()
        env["ANDROID_NDK_ROOT"] = str(ndk)
        host = {"Windows": "windows-x86_64", "Darwin": "darwin-x86_64", "Linux": "linux-x86_64"}[platform.system()]
        bindir = ndk / "toolchains/llvm/prebuilt" / host / "bin"
        prefix = trip.replace("armv7-linux", "armv7a-linux") + "26-clang"
        ext = ".cmd" if os.name == "nt" else ""
        cc, cxx, ar = bindir / (prefix + ext), bindir / (prefix + "++" + ext), bindir / ("llvm-ar.exe" if ext else "llvm-ar")
        cmake = [f"-DCMAKE_TOOLCHAIN_FILE={ndk}/build/cmake/android.toolchain.cmake", "-DANDROID_PLATFORM=android-26",
                 f"-DANDROID_ABI={ANDROID_ABI[target.arch]}", "-DANDROID_STL=c++_static"]
        flag = f"CARGO_TARGET_{key.upper()}_RUSTFLAGS"
        env[flag] = (env.get(flag, "") + " -C link-arg=-Wl,-z,max-page-size=16384").strip()
    elif target.os == "web":
        emcc = require("emcc")
        bindir = emcc.parent
        cc, cxx, ar = emcc, require("em++"), require("emar")
        toolchain = bindir / "cmake/Modules/Platform/Emscripten.cmake"
        env[f"CMAKE_TOOLCHAIN_FILE_{key}"] = str(toolchain)
        cmake = [f"-DCMAKE_TOOLCHAIN_FILE={toolchain}", "-DGODOTCPP_THREADS=OFF"]
        env[f"CFLAGS_{key}"] = (env.get(f"CFLAGS_{key}", "") + " -fPIC").strip()
        env[f"CARGO_TARGET_{key.upper()}_RUSTFLAGS"] = "-C relocation-model=pic -C panic=abort"
    elif target.os == "windows" and args.llvm_mingw:
        bindir = args.llvm_mingw.resolve() / "bin"
        prefix = trip.split("-")[0] + "-w64-mingw32-"
        # cmake-rs derives windres from the C compiler's gcc suffix.
        cc, cxx, ar = bindir / (prefix + "gcc"), bindir / (prefix + "clang++"), bindir / "llvm-ar"
        cmake = ["-DCMAKE_SYSTEM_NAME=Windows", f"-DCMAKE_SYSTEM_PROCESSOR={PROCESSOR[target.arch]}",
                 f"-DCMAKE_RC_COMPILER={bindir / (prefix + 'windres')}", "-DAMM_LLVM_MINGW=ON"]
        env["PATH"] = str(bindir) + os.pathsep + env["PATH"]
    elif target.os == "windows":
        if os.name != "nt":
            raise ValueError("Windows cross builds need --llvm-mingw DIR; native builds use the MSVC developer shell.")
        cmake = ["-A", {"arm64": "ARM64", "x86_64": "x64", "x86_32": "Win32"}[target.arch]]
    elif target.os == "linux":
        if target.name != native_target() or env.get(f"CC_{key}"):
            prefix = {"arm64": "aarch64-linux-gnu", "arm32": "arm-linux-gnueabihf", "x86_32": "i686-linux-gnu",
                      "rv64": "riscv64-linux-gnu", "x86_64": "x86_64-linux-gnu"}[target.arch]
            cc = require(env.get(f"CC_{key}", prefix + "-gcc"))
            cxx = require(env.get(f"CXX_{key}", prefix + "-g++"))
            ar = require(env.get(f"AR_{key}", prefix + "-ar"))
            cmake = ["-DCMAKE_SYSTEM_NAME=Linux", f"-DCMAKE_SYSTEM_PROCESSOR={PROCESSOR[target.arch]}",
                     "-DCMAKE_LINK_DEPENDS_USE_LINKER=FALSE"]
    if cc:
        env.update({f"CC_{key}": str(cc), f"CXX_{key}": str(cxx), f"AR_{key}": str(ar),
                    f"CARGO_TARGET_{key.upper()}_LINKER": env.get(f"CARGO_TARGET_{key.upper()}_LINKER", str(cc))})
        if target.os not in ("android", "web"):
            cmake.extend([f"-DCMAKE_CXX_COMPILER={cxx}", f"-DCMAKE_C_COMPILER={cc}"])
    # 전역 RUSTFLAGS가 있으면 Cargo가 대상별 옵션(예: Android 16K 정렬)을 무시한다.
    # 호출자가 넘긴 값과 대상별 값을 합쳐 경로 정규화도 같은 위치에서 적용한다.
    flag = f"CARGO_TARGET_{key.upper()}_RUSTFLAGS"
    maps = [(ROOT, "/amigo"), (Path.home(), "/builder")]
    if "CARGO_ENCODED_RUSTFLAGS" in env:
        flags = env["CARGO_ENCODED_RUSTFLAGS"].split("\x1f")
    else:
        flags = env.pop("RUSTFLAGS", "").split()
    flags.extend(env.pop(flag, "").split())
    flags.extend(f"--remap-path-prefix={src}={dst}" for src, dst in maps)
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(flags)
    if not trip.endswith("msvc"):
        for var in ("CFLAGS", "CXXFLAGS"):
            name = f"{var}_{key}"
            env[name] = " ".join([env.get(name, env.get(var, "")),
                                  *(f"-ffile-prefix-map={src}={dst}" for src, dst in maps)]).strip()
    return env, cmake


def rust(trip, env, shared):
    cargo = ["cargo", "rustc", "--locked", "-p", "amm-runtime", "--release", "--target-dir", ROOT / "target",
             "--target", trip, "--crate-type", "staticlib"]
    if shared:
        cargo += ["--crate-type", "cdylib"]
    run(*cargo, "--", "--print", "native-static-libs", env=env)
    base = ROOT / "target" / trip / "release"
    return base, base / ("amm_runtime.lib" if trip.endswith("msvc") else "libamm_runtime.a")


def godot(args, target, static, flags, env, build, dest, variant):
    if not (args.godot_cpp / "CMakeLists.txt").is_file():
        raise ValueError(f"godot-cpp 4.5 sources required at {args.godot_cpp}")
    if variant == "debug":
        build = build.with_name(build.name + "-debug")
    # Cargo 대상별 CXXFLAGS는 CMake가 읽지 않는다. 캐시를 재사용해도
    # 외부 godot-cpp와 생성된 바인딩의 __FILE__까지 동일한 경로로 치환한다.
    flags = list(flags)
    if target.os == "linux" and args.linux_cxx:
        flags = [v for v in flags if not v.startswith("-DCMAKE_CXX_COMPILER=")]
        flags += [f"-DCMAKE_CXX_COMPILER={require(args.linux_cxx)}"]
    cmd = ["cmake"]
    if args.flatpak_sdk:
        cmd = ["flatpak", "run", f"--filesystem={ROOT}", f"--filesystem={args.godot_cpp}:ro", "--command=cmake", args.flatpak_sdk]
        build = build.with_name(build.name + "-flatpak")
    generator = [] if target.os == "windows" and not args.llvm_mingw else ["-G", "Ninja"]
    run(*cmd, "-S", GODOT, "-B", build, *generator, "-DCMAKE_BUILD_TYPE=Release", f"-DGODOTCPP_TARGET=template_{variant}", f"-DGODOT_CPP={args.godot_cpp}",
        f"-DAMM_STATIC={static}", f"-DAMM_OUTPUT_DIR={dest}", *flags, env=env)
    run(*cmd, "--build", build, "--config", "Release", "--parallel", args.jobs, env=env)


def universal(files, dest):
    if len(files) == 1:
        install(files[0], dest)
    else:
        dest.parent.mkdir(parents=True, exist_ok=True)
        run("xcrun", "lipo", "-create", *files, "-output", dest)


def xcframework(kind, products, dest):
    inputs = [arg for path in products for arg in (kind, path)]
    with tempfile.TemporaryDirectory(dir=BUILD) as scratch:
        stage = Path(scratch) / dest.name
        run("xcodebuild", "-create-xcframework", *inputs, "-output", stage)
        install(stage, dest)


# SDK 버전과 최소 실행 버전은 다르다. Rust, cc-rs(zstd), CMake(FLAC 및 Godot)에
# 같은 하한을 주어 Xcode 업데이트 시 특정 오브젝트만 더 높은 OS를 요구하지 않게 한다.
APPLE_MIN_OS = {
    "macos": ("MACOSX_DEPLOYMENT_TARGET", "15.0"),
    "ios": ("IPHONEOS_DEPLOYMENT_TARGET", "15.0"),
    "tvos": ("TVOS_DEPLOYMENT_TARGET", "15.0"),
    "visionos": ("XROS_DEPLOYMENT_TARGET", "2.0"),
}


def apple_environment(target):
    variable, minimum = APPLE_MIN_OS[target.os]
    env = os.environ.copy()
    for key, _ in APPLE_MIN_OS.values():
        env.pop(key, None)
    env[variable] = minimum
    env["AMIGO_APPLE_MIN_OS"] = minimum
    env["CMAKE_TOOLCHAIN_FILE"] = str(ROOT / "tools/apple-sdk.cmake")
    return env


def apple(target, engines, args):
    if platform.system() != "Darwin":
        raise ValueError(f"{target.name} needs a macOS host with Xcode and its platform SDK.")
    base = BUILD / target.name
    base.mkdir(parents=True, exist_ok=True)
    env = apple_environment(target)
    deployment = "-DCMAKE_OSX_DEPLOYMENT_TARGET=" + env["AMIGO_APPLE_MIN_OS"]
    products = [rust(trip, env, target.os == "macos" and "unity" in engines) for trip in target.triples]
    statics = [static for _, static in products]
    if target.os == "macos":
        static = base / "libamm_runtime.a"
        universal(statics, static)
        if "unity" in engines:
            universal([lib / "libamm_runtime.dylib" for lib, _ in products], ENGINES / unity_file(target))
        if "unreal" in engines:
            install(static, ENGINES / unreal_files(target)[0])
        if "godot" in engines:
            for variant in ("debug", "release"):
                godot(args, target, static, ["-DCMAKE_OSX_ARCHITECTURES=arm64;x86_64", deployment], env,
                      base / "godot", (ENGINES / godot_file(target, variant)).parent, variant)
        return
    device, sim = base / "Device/libamm_runtime.a", base / "Simulator/libamm_runtime.a"
    universal(statics[:1], device)
    universal(statics[1:], sim)
    if "unity" in engines:
        xcframework("-library", [device, sim], ENGINES / unity_file(target))
    if "unreal" in engines:
        for static, dest in zip((device, sim), unreal_files(target)):
            install(static, ENGINES / dest)
    if "godot" in engines:
        for variant in ("debug", "release"):
            frameworks = []
            for sdk, arch, static in (("iphoneos", "arm64", device), ("iphonesimulator", "arm64;x86_64", sim)):
                output = base / sdk / variant
                flags = ["-DCMAKE_SYSTEM_NAME=iOS", f"-DCMAKE_OSX_SYSROOT={sdk}", f"-DCMAKE_OSX_ARCHITECTURES={arch}",
                         deployment]
                godot(args, target, static, flags, env, base / ("godot-" + sdk), output, variant)
                frameworks.append(output / "amm_godot.framework")
            xcframework("-framework", frameworks, ENGINES / godot_file(target, variant))


def native_stamp(version):
    # 같은 버전 안에서도 의존성을 교체하면 기존 바이너리와 라이선스 고지가 달라진다.
    digest = hashlib.sha256((ROOT / "runtime/Cargo.toml").read_bytes() +
                            (ROOT / "assets/licenses/amm-runtime.txt").read_bytes()).hexdigest()
    return f"{version} {digest}"


def version_stamp(target, engine):
    return BUILD / target.name / f"{engine}.version"


def build(target, engines, args):
    version = sync(ROOT)
    # 이전 성공 표식은 재빌드가 끝나야 유효해진다. 중단된 빌드를 배포하는 일을 막는다.
    for engine in engines:
        stamp = version_stamp(target, engine)
        stamp.parent.mkdir(parents=True, exist_ok=True)
        stamp.write_text("building\n")
    build_native(target, engines, args)
    check(ROOT, version)
    for engine in engines:
        version_stamp(target, engine).write_text(native_stamp(version) + "\n")


def build_native(target, engines, args):
    print(f"Preparing {target.name} ({', '.join(engines)})", flush=True)
    if target.os in APPLE:
        return apple(target, engines, args)
    trip = triples_for(target, args.llvm_mingw)[0]
    env, cmake = toolchain(target, trip, args)
    shared = target.os != "web" and ("unity" in engines or target.os == "windows")
    base, static = rust(trip, env, shared)
    if "unity" in engines:
        source = {"windows": base / "amm_runtime.dll", "web": static}.get(target.os, base / "libamm_runtime.so")
        install(source, ENGINES / unity_file(target))
    if "unreal" in engines:
        paths = [ENGINES / f for f in unreal_files(target)]
        if target.os == "windows":
            install(base / "amm_runtime.dll", paths[0])
            if trip.endswith("msvc"):
                install(base / "amm_runtime.dll.lib", paths[1])
            else:
                exports = re.findall(r"\b(amm_\w+)\(", (ROOT / "runtime/include/amm.h").read_text())
                defs = BUILD / target.name / "amm_runtime.def"
                defs.parent.mkdir(parents=True, exist_ok=True)
                defs.write_text("EXPORTS\n" + "\n".join(exports) + "\n")
                machine = {"x86_64": "i386:x86-64", "arm64": "arm64"}[target.arch]
                run(args.llvm_mingw / "bin/llvm-dlltool", "-m", machine, "-D", "amm_runtime.dll", "-d", defs, "-l", paths[1])
        else:
            install(static, paths[0])
    if "godot" in engines:
        for variant in ("debug", "release"):
            godot(args, target, static, cmake, env, BUILD / target.name / "godot", (ENGINES / godot_file(target, variant)).parent, variant)


def native_files(target, engines):
    paths = []
    if "godot" in engines:
        paths.extend(godot_file(target, variant) for variant in ("debug", "release"))
    if "unity" in engines:
        paths.append(unity_file(target))
    if "unreal" in engines:
        paths.extend(unreal_files(target))
    return paths


def unity_metadata(target):
    asset = unity_file(target)
    meta = Path(str(asset) + ".meta")
    (ENGINES / meta).write_text(unity_meta(target))
    files = [meta]
    for parent in asset.parents:
        if parent == Path("unity/Assets/Plugins"):
            break
        folder = Path(str(parent) + ".meta")
        if not (ENGINES / folder).exists():
            (ENGINES / folder).write_text(f"fileFormatVersion: 2\nguid: {asset_guid(parent)}\nfolderAsset: yes\n")
        files.append(folder)
    return files


def bundle(path, selections, files, cpp, version):
    engines = sorted({name for _, names in selections for name in names})
    # 중간 번들도 네이티브 파일만 모은다. 데모 프로젝트와 악곡은 로컬 테스트 전용이다.
    entries = {}
    for relative in files:
        source = ENGINES / relative
        for f in sorted(source.rglob("*")) if source.is_dir() else [source]:
            if f.is_file():
                entries[f] = f.relative_to(ROOT).as_posix()
    entries[ROOT / "assets/licenses/amm-runtime.txt"] = "licenses/amm-runtime.txt"
    entries[ROOT / "assets/FluidR3-LICENSE.txt"] = "licenses/FluidR3.txt"
    entries[ROOT / "assets/libFLAC-LICENSE.txt"] = "licenses/libFLAC.txt"
    entries[ROOT / "assets/licenses/unicode-segmentation-MIT.txt"] = "licenses/unicode-segmentation-MIT.txt"
    entries[ROOT / "runtime/include/amm.h"] = "include/amm.h"
    entries[ROOT / "release.toml"] = "release.toml"
    entries[ROOT / "runtime/Cargo.toml"] = "runtime/Cargo.toml"
    if "godot" in engines:
        entries[cpp / "LICENSE.md"] = "licenses/godot-cpp.txt"
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=path.parent) as scratch:
        out = Path(scratch) / path.name
        with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as archive:
            archive.writestr("platforms.txt", "".join(f"{target.name}  {' '.join(names)}\n" for target, names in selections))
            for file, member in sorted(entries.items(), key=lambda pair: pair[1]):
                archive.write(file, member)
        check(ROOT, version)
        out.replace(path)
    print(path, flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--engine", choices=("all", *ALL), default="all")
    parser.add_argument("--target", choices=tuple(TARGETS), action="append", help="repeat for a multi-platform package")
    parser.add_argument("--list-targets", action="store_true")
    parser.add_argument("--godot-cpp", type=Path, default=ROOT / "build/amm-godot-cpp")
    parser.add_argument("--linux-cxx", type=Path, help="Godot C++ compiler wrapper for a Linux baseline sysroot")
    parser.add_argument("--flatpak-sdk", help="build the native Linux Godot extension in this installed SDK")
    parser.add_argument("--ndk", type=Path, help="Android NDK root (or ANDROID_NDK_HOME)")
    parser.add_argument("--llvm-mingw", type=Path, help="LLVM-MinGW root for Windows cross builds")
    parser.add_argument("--jobs", type=int, default=4)
    parser.add_argument("--bundle", type=Path, help="write a ZIP of selected native runtimes")
    parser.add_argument("--prepare-demos", action="store_true", help="stage local demo songs outside all packages")
    parser.add_argument("--pack-only", action="store_true", help="package previously prepared outputs without recompiling")
    args = parser.parse_args()
    if args.list_targets:
        for target in TARGETS.values():
            print(f"{target.name:16} {', '.join(target.engines):20} {' '.join(target.triples)}")
        return
    if args.pack_only and not args.bundle:
        parser.error("--pack-only requires --bundle")
    args.godot_cpp = args.godot_cpp.resolve()
    if args.llvm_mingw:
        args.llvm_mingw = args.llvm_mingw.resolve()
    names = list(dict.fromkeys(args.target or [native_target()]))
    if args.jobs < 1:
        parser.error("--jobs must be positive")
    if args.flatpak_sdk and (platform.system() != "Linux" or names != [native_target()] or args.engine not in ("godot", "all")):
        parser.error("--flatpak-sdk is available for a native Linux build")
    if not args.pack_only:
        run(sys.executable, ROOT / "tools/runtime_notices.py", "--check")
    version = sync(ROOT)
    files, selections = set(), []
    for name in names:
        if name not in TARGETS:
            parser.error(f"unrecognized host {name}; select --target")
        target = TARGETS[name]
        if args.engine != "all" and args.engine not in target.engines:
            parser.error(f"{args.engine} has no {name} target in this SDK")
        engines = target.engines if args.engine == "all" else (args.engine,)
        selections.append((target, engines))
        if not args.pack_only:
            build(target, engines, args)
        for engine in engines:
            stamp = version_stamp(target, engine)
            if not stamp.is_file() or stamp.read_text().strip() != native_stamp(version):
                raise ValueError(f"{engine}/{name}: rebuild the native plugin for release {version} before packaging")
        paths = native_files(target, engines)
        for path in paths:
            if not (ENGINES / path).exists():
                raise ValueError(f"Missing {name} plugin: {ENGINES / path}")
        files.update(paths)
        if "unity" in engines:
            files.update(unity_metadata(target))
        if "unreal" in engines:
            install(ROOT / "runtime/include/amm.h", ENGINES / HEADER)
            files.add(HEADER)
    if args.prepare_demos:
        for engine in sorted({name for _, group in selections for name in group}):
            install(ROOT / "examples/first-light.amm", ENGINES / SONGS[engine] / "first-light.amm")
    # A first headless import of a new project can crash on late GDExtension
    # registration. Seed the sample index so the editor loads it at startup.
    if args.prepare_demos and any("godot" in engines for _, engines in selections):
        index = ENGINES / GODOT_EXTENSION_LIST
        index.parent.mkdir(parents=True, exist_ok=True)
        try:
            with index.open("x", encoding="utf-8") as handle:
                handle.write(GODOT_EXTENSION)
        except FileExistsError:
            pass
    if args.bundle:
        bundle(args.bundle, selections, files, args.godot_cpp, version)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
