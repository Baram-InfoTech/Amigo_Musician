"""Platform selection and engine-native asset locations for prepare-amm-engines."""
from dataclasses import dataclass
from pathlib import Path
import platform
import uuid

ALL = ("godot", "unity", "unreal")
GU = ("godot", "unity")
G = ("godot",)
APPLE = {"macos", "ios", "tvos", "visionos"}


@dataclass(frozen=True)
class Target:
    name: str
    triples: tuple[str, ...]
    engines: tuple[str, ...]

    @property
    def os(self):
        return self.name.split("-")[0]

    @property
    def arch(self):
        return self.name.partition("-")[2]


TARGETS = {}


def register(name, triples, engines=ALL):
    TARGETS[name] = Target(name, tuple(triples.split()), engines)


register("linux-x86_64", "x86_64-unknown-linux-gnu")
register("linux-arm64", "aarch64-unknown-linux-gnu")
register("linux-x86_32", "i686-unknown-linux-gnu", G)
register("linux-arm32", "armv7-unknown-linux-gnueabihf", G)
register("linux-rv64", "riscv64gc-unknown-linux-gnu", G)
register("windows-x86_64", "x86_64-pc-windows-msvc")
register("windows-arm64", "aarch64-pc-windows-msvc")
register("windows-x86_32", "i686-pc-windows-msvc", GU)
register("android-arm64", "aarch64-linux-android")
register("android-x86_64", "x86_64-linux-android")
register("android-arm32", "armv7-linux-androideabi", GU)
register("android-x86_32", "i686-linux-android", GU)
register("web", "wasm32-unknown-emscripten", GU)
register("macos", "aarch64-apple-darwin x86_64-apple-darwin")
register("ios", "aarch64-apple-ios aarch64-apple-ios-sim x86_64-apple-ios")
register("tvos", "aarch64-apple-tvos aarch64-apple-tvos-sim", ("unity", "unreal"))
register("visionos", "aarch64-apple-visionos aarch64-apple-visionos-sim", ("unity",))

ANDROID_ABI = {"arm64": "arm64-v8a", "arm32": "armeabi-v7a", "x86_64": "x86_64", "x86_32": "x86"}
PROCESSOR = {"arm64": "aarch64", "arm32": "armv7", "x86_64": "x86_64", "x86_32": "i686", "rv64": "riscv64"}


def native_target():
    os_name = {"Windows": "windows", "Linux": "linux", "Darwin": "macos"}.get(platform.system())
    if os_name == "macos":
        return os_name
    arch = platform.machine().lower()
    cpu = {"amd64": "x86_64", "aarch64": "arm64", "i686": "x86_32", "armv7l": "arm32", "riscv64": "rv64"}.get(arch, arch)
    return f"{os_name}-{cpu}"


def triples_for(target, mingw):
    if target.os == "windows" and mingw:
        return [target.triples[0].replace("msvc", "gnullvm")]
    return list(target.triples)


def godot_file(target, variant="release"):
    suffix = {"linux": ".so", "android": ".so", "windows": ".dll", "web": ".wasm",
              "macos": ".dylib", "ios": ".xcframework"}[target.os]
    folder = Path("godot/addons/amm/bin") / target.name
    if variant == "debug":
        folder /= "debug"
    return folder / (("lib" if target.os == "android" else "") + "amm_godot" + suffix)


def unity_file(target):
    folder = Path("unity/Assets/Plugins")
    if target.name == "linux-x86_64":
        return folder / "x86_64/libamm_runtime.so"
    name = {"linux": "libamm_runtime.so", "android": "libamm_runtime.so", "windows": "amm_runtime.dll",
            "web": "libamm_runtime.a", "macos": "libamm_runtime.dylib"}.get(target.os, "amm_runtime.xcframework")
    return folder / "AmigoNative" / target.name / name


def unreal_files(target):
    base = Path("unreal/Plugins/AmigoAudio/ThirdParty/AMM")
    if target.os == "windows":
        return [base / target.name / name for name in ("amm_runtime.dll", "amm_runtime.lib")]
    if target.os in {"ios", "tvos"}:
        return [base / target.name / variant / "libamm_runtime.a" for variant in ("Device", "Simulator")]
    if target.os == "android":
        return [base / "Android" / ("arm64" if target.arch == "arm64" else "x64") / "libamm_runtime.a"]
    return [base / target.name / "libamm_runtime.a"]


def unity_meta(target):
    cpu = {"arm64": "ARM64", "arm32": "ARMv7", "x86_64": "x86_64", "x86_32": "x86"}.get(target.arch, "AnyCPU")
    standalone = {"macos": "OSXUniversal", "linux": "Linux64", "windows": "Win" if target.arch == "x86_32" else "Win64"}
    selectors = {"android": ("Android", "Android"), "ios": ("iPhone", "iOS"), "tvos": ("tvOS", "tvOS"),
                 "visionos": ("VisionOS", "VisionOS"), "web": ("WebGL", "WebGL")}
    guid = "dd133ce61f428c288a996c82a3838470" if target.name == "linux-x86_64" else asset_guid(unity_file(target))
    entries = [("Any", "", 0, {})]
    if target.os in standalone:
        editor_os = {"windows": "Windows", "macos": "OSX", "linux": "Linux"}[target.os]
        entries += [("Editor", "Editor", 1, {"CPU": cpu, "OS": editor_os}),
                    ("Standalone", standalone[target.os], 1, {"CPU": cpu})]
    else:
        entries.append(("Editor", "Editor", 0, {}))
        group, name = selectors[target.os]
        entries.append((group, name, 1, {"CPU": cpu} if target.os == "android" else {}))
    lines = [f"fileFormatVersion: 2\nguid: {guid}", "PluginImporter:", "  serializedVersion: 2",
             "  isPreloaded: 0", "  defineConstraints: []", "  platformData:"]
    for group, name, enabled, settings in entries:
        lines.extend(["  - first:", (f"      {group}: {name}" if name else f"      {group}:"), "    second:", f"      enabled: {enabled}",
                      "      settings:" if settings else "      settings: {}"])
        lines.extend(f"        {key}: {value}" for key, value in settings.items())
    return "\n".join(lines) + "\n"


def asset_guid(path):
    return uuid.uuid5(uuid.NAMESPACE_URL, "org.amigo.audio/" + path.as_posix()).hex
