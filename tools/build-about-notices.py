#!/usr/bin/env python3
"""Linux 빌드 환경의 Cargo 의존성과 번들 자산에서 재현 가능한 오프라인 고지를 만든다."""
import argparse
import hashlib
import io
import json
from pathlib import Path
import re
import subprocess
import zipfile

ROOT = Path(__file__).resolve().parents[1]
ASSETS = ROOT / "android/assets"
TARGETS = ("x86_64-unknown-linux-gnu", "x86_64-pc-windows-gnu", "aarch64-linux-android",
           "armv7-linux-androideabi", "i686-linux-android", "x86_64-linux-android")


# 이미 검토한 앱 구성 요소만 허용한다. 예외 조항까지 포함해 생소한 조건은 검토 대상으로 남긴다.
APP_TERMS = {
    "Apache-2.0", "Apache-2.0 WITH LLVM-exception", "MIT", "MIT-0", "Unicode-3.0",
    "BSD-2-Clause", "BSD-3-Clause", "0BSD", "BSL-1.0", "ISC", "Zlib", "Unlicense", "CC0-1.0",
    "OFL-1.1", "Ubuntu-font-1.0",
}


def components():
    """선택한 플랫폼에서 기본 기능으로 연결되는 일반 의존성만 따라간다."""
    used = {}
    for target in TARGETS:
        meta = json.loads(subprocess.check_output([
            "cargo", "metadata", "--locked", "--offline", "--format-version", "1",
            "--filter-platform", target], cwd=ROOT))
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        packages = {p["id"]: p for p in meta["packages"]}
        name = "amigo-mobile-player" if "android" in target else "amigo-musician"
        pending = [p["id"] for p in packages.values() if not p["source"] and p["name"] == name]
        visited = set()
        while pending:
            ident = pending.pop()
            if ident in visited:
                continue
            visited.add(ident)
            if packages[ident]["source"]:
                used[ident] = packages[ident]
            for dep in nodes[ident]["deps"]:
                if any(k["kind"] is None for k in dep["dep_kinds"]):
                    pending.append(dep["pkg"])
    return sorted(used.values(), key=lambda p: (p["name"].lower(), p["version"]))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--openmpt-source", type=Path, required=True,
                        help="tools/build-openmpt.sh에서 사용하는 libopenmpt 소스 디렉터리")
    parser.add_argument("--check", action="store_true", help="기존 고지가 최신인지 확인")
    args = parser.parse_args()
    index, texts = [], {}

    def add(name, license_id, url, parts):
        refs = []
        for value in parts:
            value = value.strip().replace("\r\n", "\n")
            if not value:
                continue
            data = value.encode()
            key = "texts/" + hashlib.sha256(data).hexdigest() + ".txt"
            texts[key] = data
            if key not in refs:
                refs.append(key)
        if not refs:
            raise ValueError("고지 원문을 찾을 수 없음: " + name)
        index.append(dict(name=name, license=license_id, url=url, texts=refs))

    def files(*paths):
        return [Path(p).read_text(errors="replace") for p in paths]

    add("Amigo", "MIT", "https://github.com/Baram-InfoTech/Amigo_Musician", files(ROOT/"LICENSE"))
    assets = ROOT/"assets"
    add("FluidR3 GM", "MIT", "https://packages.debian.org/fluid-soundfont-gm", files(assets/"FluidR3-LICENSE.txt"))
    add("GNU Unifont", "OFL-1.1", "https://unifoundry.com/unifont/", files(assets/"fonts/Unifont-OFL.txt"))
    add("Noto CJK", "OFL-1.1", "https://github.com/notofonts/noto-cjk", files(assets/"Korean-font-LICENSE.txt"))
    add("Bravura", "OFL-1.1", "https://github.com/steinbergmedia/bravura", files(assets/"fonts/Bravura-LICENSE.txt"))
    add("Lua 5.4.9", "MIT", "https://www.lua.org/license.html", files(assets/"licenses/Lua-5.4-MIT.txt"))
    add("FLAC", "BSD-3-Clause", "https://xiph.org/flac/", files(assets/"libFLAC-LICENSE.txt"))
    vendor = ASSETS/"vendor"
    add("zip.js", "BSD-3-Clause", "https://github.com/gildas-lormeau/zip.js", files(vendor/"zip-LICENSE.txt"))
    add("fzstd", "MIT", "https://github.com/101arrowz/fzstd", files(vendor/"fzstd-LICENSE.txt"))
    mpt = args.openmpt_source
    stb = (mpt/"include/stb_vorbis/stb_vorbis.c").read_text()
    add("libopenmpt", "BSD-3-Clause and bundled notices", "https://lib.openmpt.org/",
        files(mpt/"LICENSE", *sorted((mpt/"src/mpt").glob("LICENSE.*")), mpt/"include/minimp3/LICENSE",
              mpt/"include/miniz/LICENSE") + [stb[stb.index("This software is available under 2 licenses"):]])
    for ami in sorted((ASSETS/"sounds").glob("*.ami")):
        with zipfile.ZipFile(ami) as bank:
            add("Amigo Instrument · " + ami.stem, "샘플 출처와 라이선스", "",
                [bank.read(n).decode() for n in sorted(bank.namelist()) if n.startswith("credits/") and not n.endswith("/")])

    for p in components():
        d = Path(p["manifest_path"]).parent
        license_id = p.get("license") or ""
        paths = {f for f in d.iterdir() if f.is_file() and re.match(r"(licen[cs]e|copying|notice|unlicense)([-.].*|$)", f.name, re.I)}
        if p.get("license_file"):
            paths.add(d/p["license_file"])
        if p["name"] == "epaint_default_fonts":
            paths.update((d/"fonts").glob("*.txt"))
        if p["name"] == "self_cell" and license_id == "Apache-2.0 OR GPL-2.0-only":
            license_id = "Apache-2.0"
            paths = {d/"LICENSE-APACHE"}
        # 엔진의 더 좁은 허용 목록은 runtime_notices.py에서 따로 검사한다.
        terms = set(re.split(r"\s+OR\s+|\s+AND\s+|\s*/\s*", license_id.replace("(", "").replace(")", "")))
        if not terms <= APP_TERMS or p["name"].startswith(("symphonia", "mp3lame", "ffmpeg-sys", "svg2pdf")):
            raise ValueError(f"배포 조건 재검토 필요: {p['name']} ({license_id})")
        if p["name"] == "zstd-sys":
            paths.add(d/"zstd/LICENSE")
        if p["name"] == "aotuv_lancer_vorbis_sys":
            paths.add(d/"vorbis_vendor/COPYING")
        if p["name"] == "ogg_next_sys":
            paths.add(d/"ogg_vendor/COPYING")
        if p["name"] in ("vorbis_rs", "ogg_next_sys", "aotuv_lancer_vorbis_sys"):
            paths.add(assets/"licenses/vorbis-rs-BSD-3-Clause.txt")
        parts = files(*sorted(paths))
        # crates.io 아카이브에 라이선스 파일이 생략된 경우 배포자가 선언한 조건을 싣는다.
        if not paths or p["name"] == "epaint_default_fonts":
            if "Apache-2.0" in license_id:
                parts += files(Path("/usr/share/common-licenses/Apache-2.0"))
            if "MIT" in license_id:
                mit = (ROOT/"LICENSE").read_text()
                parts.append(re.sub(r"^Copyright[^\n]*", "Authors: " + ", ".join(p["authors"]), mit, flags=re.M))
            if license_id in ("Unlicense", "BSL-1.0"):
                parts += files(assets/"licenses"/(license_id + ".txt"))
        name, version = p["name"], p["version"]
        url = p.get("repository") or "https://crates.io/crates/" + name
        add(name+" "+version, license_id, url, parts)

    dest = ASSETS/"about/notices.zip"
    texts["index.json"] = json.dumps(index, ensure_ascii=False, separators=(",", ":")).encode()
    data_out = io.BytesIO()
    with zipfile.ZipFile(data_out, "w") as z:
        for name, data in sorted(texts.items()):
            entry = zipfile.ZipInfo(name, (1980, 1, 1, 0, 0, 0))
            z.writestr(entry, data, compress_type=zipfile.ZIP_DEFLATED, compresslevel=9)
    if args.check:
        # zlib 버전에 따른 압축 바이트 차이는 무시하고 실제 항목과 내용을 대조한다.
        with zipfile.ZipFile(dest) as current:
            if sorted(current.namelist()) != sorted(texts) or any(current.read(k) != v for k, v in texts.items()):
                raise SystemExit("앱 고지가 오래되었습니다. --check 없이 다시 실행하세요.")
    else:
        dest.write_bytes(data_out.getvalue())
    print(f"{len(index)} components, {len(texts)-1} notice texts, {dest.stat().st_size:,} bytes")


if __name__ == "__main__":
    main()
