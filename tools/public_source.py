"""현재 커밋에서 공개용 소스 ZIP을 만든다. 작업 트리·커밋 이력·서브모듈을 복사하지 않는다."""
import argparse
import hashlib
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import tempfile
import zipfile

ROOT = Path(__file__).resolve().parents[1]
# 새 음악, 미디어, 고지 묶음은 권리 검토 후에만 파일명과 지문을 함께 승인한다.
LOCK = "packaging/public-media.sha256"
MEDIA = {".ami", ".amm", ".aml", ".amr", ".wav", ".mp3", ".flac", ".ogg", ".mid", ".mxl",
         ".sf2", ".sf3", ".png", ".jpg", ".jpeg", ".webp", ".mp4", ".webm", ".gif", ".zip",
         ".otf", ".ttf", ".woff2", ".ico", ".svg", ".bytes"}
PRIVATE = {".private", ".cache", ".codex-attachments", "non-distributable", "dist", "target",
           ".git", "signing", "build", "public-carols", "ami_studio", "replacement-orchestra", "beethoven-fifth"}
INTERNAL = {"AGENTS.md", "docs/distribution.md", "docs/unity-listing.md",
            "docs/distribution-review.md", "docs/codec-and-store-review.md",
            "docs/store-readiness.md", "tools/music_credits.py"}
FORBIDDEN = {".eml", ".msg", ".safetensors", ".ckpt", ".gguf", ".whl",
             ".p12", ".pem", ".pfx", ".jks", ".keystore", ".key", ".aab", ".apk", ".dll", ".so",
             ".msi", ".exe", ".flatpak", ".deb", ".unitypackage", ".rar", ".7z"}
SECRET = re.compile(rb"-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----|\b(?:github_pat_|gh[pousr]_)[\w-]{30,}")
LOCAL_ONLY = re.compile(
    rb"ace[-_ ](?:flash|lego|music|step)|acemusic\.ai|AMIGO_ACE_(?:FLASH|LEGO)|"
    rb"AMIGO_LEGO_HOME|ACEMUSIC_HOST|ACE[ -]Music|V1[ -]Flash|--ace-worker",
    re.IGNORECASE,
)


def read_approvals(text):
    approved = {}
    for row in text.splitlines():
        digest, name = row.split("  ", 1)
        if name in approved or not re.fullmatch(r"[0-9a-f]{64}", digest):
            raise ValueError(f"잘못된 공개 목록 항목: {name}")
        approved[name] = digest
    return approved


def check_media(name, digest, approved):
    if PurePosixPath(name).suffix.lower() in MEDIA and digest != approved.pop(name, None):
        raise ValueError(f"미검토 또는 변경된 미디어: {name}")


def validate(archive):
    with zipfile.ZipFile(archive) as bundle:
        # 작업 트리에 남은 다른 버전의 허용 목록이 판정에 섞이지 않게 한다.
        if len(set(bundle.namelist())) != len(bundle.namelist()):
            raise ValueError("중복 ZIP 경로")
        approved = read_approvals(bundle.read(LOCK).decode("utf-8"))
        for item in bundle.infolist():
            if item.is_dir():
                continue
            path = PurePosixPath(item.filename)
            suffix = path.suffix.lower()
            if (path.as_posix() in INTERNAL or path.match("docs/ace-*.md")
                    or path.is_absolute() or ".." in path.parts or PRIVATE.intersection(path.parts)
                    or suffix in FORBIDDEN or path.name.startswith((".env", ".token"))
                    or item.external_attr >> 28 == 10 or item.file_size > 100 * 1024**2):
                raise ValueError(f"공개 불가 경로 또는 크기: {path}")
            data = bundle.read(item)
            if SECRET.search(data):
                raise ValueError(f"비공개 키 형식 발견: {path}")
            if path.as_posix() != "Cargo.toml" and suffix not in {".rs", ".py", ".sh"}:
                if LOCAL_ONLY.search(item.filename.encode()) or LOCAL_ONLY.search(data):
                    raise ValueError(f"공개 문서 또는 자료에 로컬 전용 항목 포함: {path}")
            check_media(str(path), hashlib.sha256(data).hexdigest(), approved)
    if approved:
        raise ValueError(f"공개 목록에서 누락됨: {sorted(approved)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    commit = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=ROOT, text=True).strip()
    # GitHub의 브랜치 공개와 달리 git archive는 .gitattributes의 export-ignore를 따른다.
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "source.zip"
        subprocess.run(["git", "archive", "--format=zip", "-o", path, commit], cwd=ROOT, check=True)
        validate(path)
        args.output.parent.mkdir(parents=True, exist_ok=True)
        with path.open("rb") as src, args.output.open("xb") as dest:
            shutil.copyfileobj(src, dest)
    print(commit, args.output)


if __name__ == "__main__":
    main()
