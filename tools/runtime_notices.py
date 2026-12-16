"""엔진 런타임의 모든 대상에 대한 일반 의존성과 선택한 라이선스 원문을 수집한다."""
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
NOTICES = ROOT / "assets/licenses/amm-runtime.txt"


def selected(package):
    """OR에서 조건 하나를 선택한다. 알지 못하는 AND/예외 조합은 검토 전까지 거부한다."""
    d = Path(package["manifest_path"]).parent
    license_id = package["license"]
    name = package["name"]
    paths = {p.name.lower(): p for p in d.iterdir() if p.is_file()}
    if license_id in ("BSD-3-Clause", "BSD-3-Clause AND BSD-2-Clause"):
        files = [p for key, p in sorted(paths.items()) if key.startswith("license")]
        if name == "zstd-sys":
            files.append(d/"zstd/LICENSE")
    elif license_id == "Unlicense":
        files = [ROOT/"assets/licenses/Unlicense.txt"]
    elif license_id == "(MIT OR Apache-2.0) AND Unicode-3.0":
        license_id = "MIT AND Unicode-3.0"
        files = [d/"LICENSE-MIT", d/"LICENSE-UNICODE"]
    elif "MIT-0" in license_id.split(" OR "):
        license_id, files = "MIT-0", [d/"LICENSE-MIT0"]
    elif "MIT" in license_id.split(" OR "):
        license_id = "MIT"
        if name == "r-efi":
            authors = (d/"AUTHORS").read_text()
            copyright = authors.split("COPYRIGHT: (ordered alphabetically)")[1].split("AUTHORS:")[0]
            terms = authors.split("AUTHORS-MIT:")[1].split("AUTHORS-ASL:")[0]
            return license_id, [copyright.strip() + "\n\n" + terms.strip()]
        files = [next(paths[k] for k in ("license-mit", "license", "license.md") if k in paths)]
    else:
        raise ValueError(f"라이선스 검토 필요: {name} {license_id}")
    return license_id, [f.read_text().strip() for f in files]


def generate():
    # cargo tree와 metadata는 Cargo가 출력하는 규격화된 값만 사용한다.
    names = subprocess.check_output([
        "cargo", "tree", "--offline", "--locked", "-p", "amm-runtime", "--target", "all",
        "-e", "normal,no-proc-macro", "--prefix", "none", "-f", "{p}"], cwd=ROOT, text=True)
    wanted = {tuple(line.split()[:2]) for line in names.splitlines() if not line.startswith("amm-runtime ")}
    meta = json.loads(subprocess.check_output([
        "cargo", "metadata", "--locked", "--offline", "--format-version", "1"], cwd=ROOT))
    crates = {(p["name"], "v"+p["version"]): p for p in meta["packages"] if p["source"]}
    sections = ["Amigo Audio runtime | third-party software across supported targets",
                "Each entry lists the license(s) selected for distribution."]
    for key in sorted(wanted):
        package = crates[key]
        license_id, texts = selected(package)
        if not texts or not all(texts):
            raise ValueError(f"라이선스 원문 누락: {key}")
        sections.append(f"=== {' '.join(key)} | {license_id} ===\n\n" + "\n\n".join(texts))
    return "\n\n".join(sections) + "\n"


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    text = generate()
    if args.check:
        if NOTICES.read_text() != text:
            raise SystemExit("런타임 고지를 갱신하세요. python3 tools/runtime_notices.py")
    else:
        NOTICES.write_text(text)
    print(f"{text.count('=== ')} runtime components")
