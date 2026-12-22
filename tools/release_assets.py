"""GitHub 릴리스에 넣을 파일을 명시하고, 누락되거나 뒤섞인 빌드를 차단한다."""
import hashlib
import json
import plistlib
import re
import sys
import subprocess
import tarfile
import zipfile

from amm_engine_targets import ANDROID_ABI, TARGETS, godot_file, unity_file, unreal_files
from release_version import ROOT, check

DIST = ROOT / "dist"
APPIMAGES = ("Musician", "Player", "Instrument")
SIGNATURES = ("SHA256SUMS", "SHA256SUMS.asc", "amigo-release-public.asc")


def packages(v, signed):
    return (
        f"amigo-suite_{v}-1_amd64.deb",
        f"amigo-suite-{v}-x86_64.flatpak",
        f"amigo-suite-{v}-x64.msi",
        f"amigo-suite-{v}-windows-x64-portable.zip",
        f"amigo-godot-addon-{v}.zip",
        f"com.amigo.audio-{v}.tgz",
        f"AmigoAudio-Unreal-{v}.zip",
        "amigo-handbook.zip",
        *(f"Amigo-{app}-{v}-x86_64.AppImage" for app in APPIMAGES),
        f"amigo-suite-{v}-{'release' if signed else 'unsigned'}.apk",
    )


def require(condition, message):
    if not condition:
        raise ValueError(message)


def check_files(folder, names):
    actual = {f.name for f in folder.iterdir()}
    require(actual == set(names), f"누락 또는 예상 외 파일: {actual ^ set(names)}")
    for name in names:
        path = folder / name
        require(not path.is_symlink() and path.is_file() and 0 < path.stat().st_size < 2**31, name)


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def checksums(folder, names):
    return "".join(f"{digest(folder / name)}  {name}\n" for name in names)


def linux_abi(data, limit):
    versions = [tuple(map(int, v)) for v in re.findall(rb"GLIBC_(\d+)\.(\d+)", data)]
    require(versions and max(versions) <= (2, limit), f"GLIBC 요구 버전 확인 필요: {set(versions)}")


def verify_appimage(path, app, version):
    # 승인 전에는 내려받은 프로그램을 실행하지 않고 파일 시스템을 읽는다.
    with path.open("rb") as stream:
        runtime = stream.read(944632)
    require(hashlib.sha256(runtime).hexdigest() ==
            "2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d", path)

    def read(name):
        return subprocess.check_output(["unsquashfs", "-cat", "-o", str(len(runtime)), path, name])

    binary = "amigo-" + app.lower()
    require(read("app-name").strip() == binary.encode() and read("version").strip() == version.encode(), path)
    require(read("AppRun").startswith(b"#!/bin/sh") and read("desktop.py"), path)
    targets = ["usr/bin/" + binary]
    if app == "Musician":
        targets.append("usr/bin/amigo-mcp")
    if app == "Player":
        targets.append("usr/lib/libopenmpt.so.0")
    for target in targets:
        elf = read(target)
        require(elf[:6] == b"\x7fELF\x02\x01" and elf[18:20] == b"\x3e\x00", target)
        linux_abi(elf, 31)


def verify_xcframework(path, platform, read, size):
    # XCFramework는 디렉터리다. 각 슬라이스가 가리키는 바이너리까지 확인한다.
    entries = plistlib.loads(read(path + "/Info.plist"))["AvailableLibraries"]
    expected = {"device": {"arm64"}, "simulator": {"arm64", "x86_64"} if platform == "ios" else {"arm64"}}
    sdk = "xros" if platform == "visionos" else platform
    for item in entries:
        variant = item.get("SupportedPlatformVariant", "device")
        require(item["SupportedPlatform"] == sdk and variant in expected, f"{path}: {sdk}/{variant}")
        require(set(item["SupportedArchitectures"]) == expected.pop(variant), f"{path}: {variant} CPU")
        binary = f"{path}/{item['LibraryIdentifier']}/{item['BinaryPath']}"
        require(size(binary) > 0, binary)
    require(not expected, f"{path}: 누락된 슬라이스 {list(expected)}")


def verify_targets(engine, manifest):
    expected = [t.name for t in TARGETS.values() if engine in t.engines]
    require(manifest.decode().splitlines() == expected, f"{engine}: platforms.txt 불일치")


def verify_packages(folder, v, signed=False):
    names = packages(v, signed)
    check_files(folder, names)
    deb, flatpak, msi, portable, godot, unity, unreal, guide, *images, apk = (folder / n for n in names)
    for app, image in zip(APPIMAGES, images, strict=True):
        verify_appimage(image, app, v)
    for path, magic in [(deb, b"!<arch>\n"), (msi, bytes.fromhex("d0cf11e0a1b11ae1"))]:
        with path.open("rb") as f:
            require(f.read(len(magic)) == magic, path)
    require(flatpak.stat().st_size > 1024**2, flatpak)
    for path in (portable, guide, apk, godot, unreal):
        with zipfile.ZipFile(path) as z:
            require(z.testzip() is None and len(set(z.namelist())) == len(z.namelist()), path)
    with zipfile.ZipFile(portable) as z:
        for app in ("musician", "player", "instrument", "mcp"):
            z.getinfo(f"Amigo Suite/amigo-{app}.exe")
    with zipfile.ZipFile(guide) as z:
        for page in ("index", "tutorial", "instruments", "privacy"):
            z.getinfo(f"musician-guide/{page}.html")
    with zipfile.ZipFile(apk) as z:
        for abi in ANDROID_ABI.values():
            for lib in ("amigo_player", "openmpt"):
                z.getinfo(f"lib/{abi}/lib{lib}.so")
    with zipfile.ZipFile(godot) as g, zipfile.ZipFile(unreal) as u, tarfile.open(unity) as t:
        require(g.read("addons/amm/VERSION").decode().strip() == v, godot)
        require(json.load(t.extractfile("package/package.json"))["version"] == v, unity)
        require(json.loads(u.read("AmigoAudio/AmigoAudio.uplugin"))["VersionName"] == v, unreal)
        # 부분 패키징도 가능한 도구이므로 릴리스에서는 엔진별 전체 목록과 파일을 모두 검사한다.
        verify_targets("godot", g.read("addons/amm/platforms.txt"))
        verify_targets("unity", t.extractfile("package/platforms.txt").read())
        verify_targets("unreal", u.read("AmigoAudio/platforms.txt"))
        require(t.getmember("package/Editor/AmmAppleBuild.cs").size > 0, "Unity Apple build hook")
        for target in TARGETS.values():
            if "godot" in target.engines:
                for variant in ("debug", "release"):
                    p = godot_file(target, variant).relative_to("godot").as_posix()
                    if p.endswith(".xcframework"):
                        verify_xcframework(p, target.os, g.read, lambda name: g.getinfo(name).file_size)
                    else:
                        require(g.getinfo(p).file_size > 0, p)
                    if target.os == "linux":
                        linux_abi(g.read(p), 31)
            if "unity" in target.engines:
                p = "package/Runtime/" + unity_file(target).relative_to("unity/Assets").as_posix()
                if p.endswith(".xcframework"):
                    verify_xcframework(p, target.os, lambda name: t.extractfile(name).read(),
                                       lambda name: t.getmember(name).size)
                else:
                    require(t.getmember(p).size > 0, p)
                if target.os == "linux":
                    linux_abi(t.extractfile(p).read(), 28)
            if "unreal" in target.engines:
                for path in unreal_files(target):
                    p = path.relative_to("unreal/Plugins").as_posix()
                    require(u.getinfo(p).file_size > 0, p)


if __name__ == "__main__":
    version = check(ROOT)
    if sys.argv[1:] != ["verify"]:
        sys.exit("usage: release_assets.py verify")
    verify_packages(DIST, version)
    print("### Verified packages\n\n```text")
    manifest = checksums(DIST, packages(version, False))
    (ROOT / "build").mkdir(exist_ok=True)
    (ROOT / "build/unsigned.sha256").write_text(manifest)
    print(manifest, end="")
    print("```")
