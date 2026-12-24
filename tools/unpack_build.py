"""Actions에서 해시 검증을 마친 외부 ZIP만 풀고 내부 패키지 바이트는 보존한다."""
import argparse
from pathlib import Path
import shutil
import zipfile

from amm_engine_targets import APPLE, TARGETS
from release_assets import packages
from release_version import ROOT, check


def unpack(source: Path, output: Path, names):
    # 원본 다운로드 파일명은 저장소 서비스에 따라 다르다. ZIP 내부 파일명만 신뢰 목록과 비교한다.
    pending = set(names)
    output.mkdir(parents=True, exist_ok=True)
    for path in sorted(source.rglob("*")):
        if not path.is_file():
            continue
        with zipfile.ZipFile(path) as archive:
            for member in archive.infolist():
                name = member.filename
                if name not in pending:
                    raise ValueError(f"Unexpected or duplicate build file: {name}")
                pending.remove(name)
                with archive.open(member) as src, (output / name).open("xb") as dst:
                    shutil.copyfileobj(src, dst, 1024 * 1024)
    if pending:
        raise ValueError(f"Missing build files: {sorted(pending)}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("kind", choices=("native", "package"))
    kind = parser.parse_args().kind
    if kind == "native":
        expected = [("amm-engines-" if target in APPLE else "native-") + target + ".zip"
                    for target in TARGETS]
        dest = ROOT / "build/native"
    else:
        expected = packages(check(ROOT), signed=False)
        dest = ROOT / "dist"
    unpack(ROOT / "build" / f"{kind}-archives", dest, expected)
