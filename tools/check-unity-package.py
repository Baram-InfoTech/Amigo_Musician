#!/usr/bin/env python3
"""Unity로 내보낸 실제 파일의 경로, 고지, 네이티브 대상과 데모 참조를 검사한다."""
import argparse
import hashlib
from pathlib import Path, PurePosixPath
import re
import subprocess
import tarfile

from amm_engine_targets import APPLE, TARGETS, unity_file

ROOT = Path(__file__).resolve().parents[1]
BASE = "Assets/AmigoAudio"
DEMO = "Samples/"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def audit(path):
    # 임의 경로에 풀지 않는다. 디렉터리는 asset 본문 없이 meta와 pathname만 있다.
    records = {}
    total = 0
    with tarfile.open(path, "r|gz") as package:
        for item in package:
            if item.isdir():
                continue
            parts = PurePosixPath(item.name).parts
            require(item.isfile() and len(parts) == 2 and re.fullmatch("[a-f0-9]{32}", parts[0]),
                    f"잘못된 항목 {item.name}")
            guid, key = parts
            record = records.setdefault(guid, {})
            require(key not in record, f"중복 항목 {item.name}")
            total += item.size
            require(total < 6_000_000_000, "6 GB 한도 초과")
            data = package.extractfile(item)
            if key == "asset":
                record[key] = hashlib.file_digest(data, "sha256").digest()
            else:
                require(item.size < 4_000_000, f"큰 메타데이터 {item.name}")
                record[key] = data.read()
    assets, seen, names = {}, {}, set()
    for guid, record in records.items():
        name = record["pathname"].decode()
        require(name == BASE or name.startswith(BASE + "/"), f"루트 밖 경로 {name}")
        require(len(name) < 150 and not set(name.split("/")) & {"..", ".", ""}
                and "\\" not in name and "assetstoretools" not in name.lower(), name)
        require(name.casefold() not in names, f"중복 경로 {name}")
        names.add(name.casefold())
        require(b"guid: " + guid.encode() in record["asset.meta"], f"GUID 불일치 {name}")
        if "asset" not in record:
            require(b"folderAsset: yes" in record["asset.meta"], f"본문 없음 {name}")
            continue
        key = name.removeprefix(BASE + "/")
        require(Path(name).suffix.lower() in {".dll", ".a", ".so", ".jslib", ".cs", ".asmdef",
                ".bytes", ".unity", ".txt", ".md"}, f"미검토 파일 {name}")
        digest = record["asset"]
        require(digest not in seen, f"중복 본문 {seen.get(digest)} / {name}")
        seen[digest] = name
        assets[key] = digest

    def compare(name, source):
        require(assets.get(name) == hashlib.sha256(source.read_bytes()).digest(),
                f"누락 또는 현재 소스와 불일치 {name}")

    for name, source in {
        "licenses/Amigo-MIT.txt": "LICENSE",
        "licenses/FluidR3.txt": "assets/FluidR3-LICENSE.txt",
        "licenses/LLVM-LICENSE.txt": "engines/packages/LLVM-LICENSE.txt",
        "licenses/libFLAC.txt": "assets/libFLAC-LICENSE.txt",
        "licenses/amm-runtime.txt": "assets/licenses/amm-runtime.txt",
        "licenses/unicode-segmentation-MIT.txt": "assets/licenses/unicode-segmentation-MIT.txt",
        "Third-Party Notices.txt": "engines/packages/Third-Party Notices.txt",
        "Samples.md": "engines/Samples/README.md",
        "Runtime/AmmPlayer.cs": "engines/unity/Assets/Amigo/AmmPlayer.cs",
    }.items():
        compare(name, ROOT / source)
    for name in ("DiscoLyrics.bytes",
                 "ArcadeBand.ami", "DiscoShark.amm", "DiscoShark.bytes", "DiscoShark.txt"):
        compare(DEMO + (name + ".bytes" if name.endswith((".amm", ".ami")) else name), ROOT / "engines/Samples" / name)
    for name in ("DiscoShark.cs", "DiscoShark.unity", "Amigo.Audio.DiscoShark.asmdef"):
        compare(DEMO + name, ROOT / "engines/Samples/unity" / name)
    require("README.md" in assets, "오프라인 매뉴얼 없음")
    compare("Runtime/Plugins/WebGL/AmmAudio.jslib", ROOT / "engines/unity/Assets/Plugins/WebGL/AmmAudio.jslib")
    compare("Runtime/Amigo.Audio.asmdef", ROOT / "engines/packages/unity/Runtime/Amigo.Audio.asmdef")
    expected = [t for t in TARGETS.values() if "unity" in t.engines and t.os not in APPLE]
    require({k for k in assets if k.endswith((".cs", ".jslib"))} ==
            {"Runtime/AmmPlayer.cs", "Runtime/Plugins/WebGL/AmmAudio.jslib", DEMO + "DiscoShark.cs"},
            "플러그인 코드 목록 재검토 필요")
    require(sum(k.endswith((".dll", ".so", ".a")) for k in assets) == len(expected), "네이티브 대상 수 불일치")
    platforms = "".join(t.name + "\n" for t in expected).encode()
    require(assets.get("platforms.txt") == hashlib.sha256(platforms).digest(), "지원 플랫폼 목록 불일치")
    for target in expected:
        source = unity_file(target)
        binary = ROOT / "engines" / source
        compare("Runtime/" + source.relative_to("unity/Assets").as_posix(), binary)
        if target.os == "linux":
            # 바이너리를 실행하지 않고, 패키지와 동일한 파일의 심볼 버전만 읽는다.
            symbols = subprocess.check_output(["readelf", "--version-info", binary], text=True)
            versions = [tuple(map(int, v.split("."))) for v in re.findall(r"GLIBC_([0-9.]+)", symbols)]
            require(versions and max(versions) <= (2, 28), f"{target.name} glibc 기준 초과 또는 정보 누락")
            print(target.name, "GLIBC_" + ".".join(map(str, max(versions))))
    print(f"{len(assets)} files, {len(expected)} native targets, longest path {max(map(len, names))}, {total:,} bytes")
    with path.open("rb") as f:
        print(hashlib.file_digest(f, "sha256").hexdigest(), path)


if __name__ == "__main__":
    cli = argparse.ArgumentParser()
    cli.add_argument("package", type=Path)
    audit(cli.parse_args().package)
