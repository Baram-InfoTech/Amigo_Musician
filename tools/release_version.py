#!/usr/bin/env python3
"""머지할 변경의 파일 형식 영향으로 버전을 정하고 모든 배포 대상에 적용한다."""
import argparse
from contextlib import contextmanager
from dataclasses import dataclass
import json
import os
from pathlib import Path
import re
import stat
import subprocess
import sys
import tempfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
RELEASE = "release.toml"
ANDROID = "android/AndroidManifest.xml"
UNITY = "engines/packages/unity/package.json"
UNREAL = "engines/unreal/Plugins/AmigoAudio/AmigoAudio.uplugin"
CRATES = {
    "Cargo.toml": "amigo-musician",
    "runtime/Cargo.toml": "amm-runtime",
    "android/native/Cargo.toml": "amigo-mobile-player",
}
NUMBER = r"(?:0|[1-9][0-9]*)"
FORMATS = ("AMI", "AMM", "AML", "AMR")


def version_tuple(value):
    if not re.fullmatch(rf"{NUMBER}\.{NUMBER}\.{NUMBER}", value):
        raise ValueError(f"릴리스 버전은 정규화된 X.Y.Z 형식이어야 합니다: {value!r}")
    parts = tuple(map(int, value.split(".")))
    if any(n > limit for n, limit in zip(parts, (255, 255, 65535))):
        raise ValueError(f"Windows MSI 버전 범위를 벗어났습니다: {value}")
    return parts


@dataclass(frozen=True)
class Release:
    version: str
    build: int

    def __post_init__(self):
        if not isinstance(self.version, str):
            raise ValueError("공개 버전은 문자열이어야 합니다.")
        version_tuple(self.version)
        if type(self.build) is not int or not 1 <= self.build <= 2_100_000_000:
            raise ValueError(f"Android 빌드 번호 범위를 벗어났습니다: {self.build}")

    @classmethod
    def read(cls, text):
        data = tomllib.loads(text)
        return cls(data.get("version"), data.get("build"))


def next_release(base, added=(), migration=(), requested=None):
    """하나의 머지에 포함된 모든 변경 중 가장 큰 영향만 한 번 적용한다."""
    added, migration = set(added), set(migration)
    unknown = (added | migration).difference(FORMATS)
    if unknown:
        raise ValueError(f"알 수 없는 파일 형식: {', '.join(sorted(unknown))}")
    if requested is not None:
        return Release(requested, base.build + (requested != base.version))

    major, minor, patch = version_tuple(base.version)
    # AMR은 선택적 작업 이력이다. AMI·AMM·AML의 판독 가능성만 승급 기준에 넣는다.
    if migration - {"AMR"}:
        version = f"{major + 1}.0.0"
    elif added - {"AMR"}:
        version = f"{major}.{minor + 1}.0"
    else:
        version = f"{major}.{minor}.{patch + 1}"
    return Release(version, base.build + 1)


def merge_plan(root, base_ref, **changes):
    # 작업 브랜치에서 여러 번 실행해도 항상 머지 대상의 같은 번호에서 계산한다.
    result = subprocess.run(
        ["git", "show", "--end-of-options", f"{base_ref}:{RELEASE}"],
        cwd=root, capture_output=True, encoding="utf-8",
    )
    if result.returncode:
        raise ValueError(f"{base_ref}의 {RELEASE}을 읽을 수 없습니다. --base로 머지 대상을 확인하세요.")
    return next_release(Release.read(result.stdout), **changes)


@dataclass(frozen=True)
class Field:
    path: str
    selector: str

    def span(self, content):
        matches = list(re.finditer(self.selector, content, re.MULTILINE))
        if len(matches) != 1:
            raise ValueError(f"{self.path}: 버전 필드를 한 곳으로 식별할 수 없습니다 ({self.selector})")
        return matches[0].span(1)


def fields():
    quoted = r'"([^"\r\n]+)"'
    package = r"^\[package\][^\n]*\n(?:(?!^\[)[\s\S])*?^version\s*=\s*"
    versions = [Field(RELEASE, r"^version\s*=\s*" + quoted),
                Field(ANDROID, r"\bandroid:versionName\s*=\s*" + quoted),
                Field(UNITY, "version"),
                Field(UNREAL, "VersionName")]
    versions.extend(Field(path, package + quoted) for path in CRATES)
    builds = [Field(RELEASE, r"^build\s*=\s*([0-9]+)\s*$"),
              Field(ANDROID, r'\bandroid:versionCode\s*=\s*"([0-9]+)"'),
              Field(UNREAL, "Version")]
    # Cargo.lock에는 외부 크레이트도 있다. 워크스페이스 소유 패키지만 갱신한다.
    locked = [Field("Cargo.lock", rf'^\[\[package\]\]\r?\nname = "{name}"\r?\nversion = ' + quoted + r'(?!\r?\nsource = )')
              for name in CRATES.values()]
    return versions, builds, locked


@contextmanager
def packaging_lock(root):
    # make -j, 앱 패키저와 엔진 패키저가 동시에 시작해도 빌드 번호는 한 번만 올라간다.
    lock = root / "build/release-version.lock"
    lock.parent.mkdir(exist_ok=True)
    with lock.open("a+b") as handle:
        if os.name == "nt":
            import msvcrt
            if handle.tell() == 0:
                handle.write(b"0")
                handle.flush()
            handle.seek(0)
            msvcrt.locking(handle.fileno(), msvcrt.LK_LOCK, 1)
        else:
            import fcntl
            fcntl.flock(handle, fcntl.LOCK_EX)
        yield


def replace_file(path, data):
    temp = None
    try:
        with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as output:
            temp = Path(output.name)
            output.write(data.encode("utf-8"))
        os.chmod(temp, stat.S_IMODE(path.stat().st_mode))
        os.replace(temp, path)
    finally:
        if temp is not None:
            temp.unlink(missing_ok=True)


def reconcile(root, requested=None, check=False, *, target=None):
    versions, builds, locked = fields()
    all_fields = versions + builds + locked
    paths = {field.path for field in all_fields}
    original = {path: (root / path).read_bytes().decode("utf-8") for path in paths}
    # 엔진이 직접 읽는 JSON은 표준 파서로 갱신한다. TOML·XML의 주석과 Cargo.lock의 나머지 항목은 보존한다.
    manifests = {path: json.loads(original[path]) for path in (UNITY, UNREAL)}
    spans = {}
    values = {}
    for field in all_fields:
        path = field.path
        if path in manifests:
            value = manifests[path].get(field.selector)
            expected = int if field in builds else str
            if type(value) is not expected:
                raise ValueError(f"{path}: {field.selector} 필드 형식 오류")
            values[field] = str(value)
        else:
            start, end = field.span(original[path])
            spans[field] = (start, end)
            values[field] = original[path][start:end]

    current = Release.read(original[RELEASE])
    if requested is not None:
        target = next_release(current, requested=requested)
    # 개별 매니페스트의 번호가 달라도 배포할 때는 확정된 공통 번호로 복구한다.
    target = target or current
    version, build = target.version, target.build
    pending = {}
    for field in all_fields:
        value = str(build) if field in builds else version
        if values[field] != value:
            pending.setdefault(field.path, []).append((field, value))
    if check and pending:
        raise ValueError(f"{version} (빌드 {build}) 동기화 필요: {', '.join(pending)}")
    # 기준 파일부터 원자적으로 교체한다. 중간에 중단돼도 sync가 같은 번호로 마무리한다.
    for path in sorted(pending, key=lambda name: (name != RELEASE, name)):
        if path in manifests:
            for field, value in pending[path]:
                manifests[path][field.selector] = int(value) if field in builds else value
            data = json.dumps(manifests[path], ensure_ascii=False, indent=2) + "\n"
        else:
            data = original[path]
            changes = [(*spans[field], value) for field, value in pending[path]]
            for start, end, value in sorted(changes, reverse=True):
                data = data[:start] + value + data[end:]
        replace_file(root / path, data)
    return version


def sync(root=ROOT, requested=None):
    with packaging_lock(root):
        return reconcile(root, requested)


def prepare_merge(root=ROOT, base_ref="main", **changes):
    with packaging_lock(root):
        target = merge_plan(root, base_ref, **changes)
        return reconcile(root, target=target)


def check(root=ROOT, expected=None):
    current = reconcile(root, check=True)
    if expected is not None and current != expected:
        raise ValueError(f"빌드 도중 릴리스가 {expected}에서 {current}으로 바뀌었습니다. 새 버전으로 다시 빌드하세요.")
    return current


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="action", required=True)
    validate = commands.add_parser("check", help="공통 버전 일치 여부 확인")
    validate.add_argument("--expect", metavar="X.Y.Z", help="빌드 시작 때의 버전과 대조")
    resolve = commands.add_parser("sync", help="확정된 버전으로 동기화")
    resolve.add_argument("--set", dest="requested", metavar="X.Y.Z", help="공통 버전 수동 지정")
    for name, help_text in (("plan", "머지할 버전 미리 보기"), ("next", "머지할 버전 적용")):
        cmd = commands.add_parser(name, help=help_text)
        cmd.add_argument("--base", default="main", help="머지 대상 Git 참조 (기본 main)")
        cmd.add_argument("--added", nargs="+", choices=FORMATS, type=str.upper,
                         action="extend", default=[], help="기존 파일을 읽을 수 있는 형식 확장")
        cmd.add_argument("--migration", nargs="+", choices=FORMATS, type=str.upper,
                         action="extend", default=[], help="기존 파일 변환이 필요한 변경")
        cmd.add_argument("--set", dest="requested", metavar="X.Y.Z", help="자동 계산보다 우선할 버전")
    args = parser.parse_args()
    if args.action == "check":
        print(check(ROOT, args.expect))
    elif args.action == "sync":
        print(sync(ROOT, args.requested))
    else:
        changes = dict(added=args.added, migration=args.migration, requested=args.requested)
        if args.action == "plan":
            print(merge_plan(ROOT, args.base, **changes).version)
        else:
            print(prepare_merge(ROOT, args.base, **changes))


if __name__ == "__main__":
    try:
        main()
    except (ValueError, OSError) as error:
        sys.exit(str(error))
