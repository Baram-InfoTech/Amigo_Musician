"""서명하기 전에 .changes → .dsc → 원본·데비안 파일의 해시 및 배포 대상 전체를 대조한다."""
import argparse
from email.parser import Parser
import hashlib
from pathlib import Path
import re

from ppa import NAME, versions
from release_assets import check_files, checksums, digest, require


def inspect_control(folder, name, version, files, **fields):
    text = (folder / name).read_text()
    headers = Parser().parsestr(text)
    require(not headers.defects and not headers.get_payload(), name)
    for key, expected in {"Source": NAME, "Version": version, **fields}.items():
        require(headers.get_all(key) == [expected], f"{name}: {key}")
    for key in ("Checksums-Sha256", "Checksums-Sha1", "Files"):
        values = headers.get_all(key, [])
        require(len(values) == 1, key)
        found = set()
        for line in values[0].strip().splitlines():
            checksum, size, *_, entry = line.split()
            require(entry in files and entry not in found, f"{name}: {entry}")
            found.add(entry)
            path = folder / entry
            require(path.stat().st_size == int(size), entry)
            if key == "Checksums-Sha256":
                require(digest(path) == checksum, entry)
        require(found == files, f"{name}: {key}")


def verify(folder, tag, revision):
    match = re.fullmatch(r"v?([0-9]+\.[0-9]+\.[0-9]+)(?:-.*)?", tag)
    require(match, "버전이 필요합니다.")
    upstream, builds = versions(match[1], tag, revision)
    orig = f"{NAME}_{upstream}.orig.tar.xz"
    names = [orig]
    for version in builds.values():
        names.extend(f"{NAME}_{version}{suffix}" for suffix in
                     (".debian.tar.xz", ".dsc", "_source.buildinfo", "_source.changes"))
    check_files(folder, names)
    for series, version in builds.items():
        base = f"{NAME}_{version}"
        files = {orig, base + ".debian.tar.xz"}
        inspect_control(folder, base + ".dsc", version, files, Architecture="amd64")
        inspect_control(folder, base + "_source.changes", version,
                        files | {base + ".dsc", base + "_source.buildinfo"},
                        Architecture="source", Distribution=series)
    manifest = checksums(folder, names)
    return manifest, hashlib.sha256(manifest.encode()).hexdigest()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path)
    parser.add_argument("tag")
    parser.add_argument("revision", type=int)
    parser.add_argument("--expected")
    args = parser.parse_args()
    summary, sha = verify(args.directory, args.tag, args.revision)
    if args.expected is not None:
        require(sha == args.expected, "소스 패키지가 빌드 이후 변경되었습니다.")
    print(summary, end="")
    print(sha)
