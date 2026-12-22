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
         ".sf2", ".sf3", ".png", ".jpg", ".jpeg", ".webp", ".mp4", ".webm", ".vtt", ".gif", ".zip",
         ".otf", ".ttf", ".woff2", ".ico", ".svg", ".bytes"}
PRIVATE = {".private", ".cache", ".codex-attachments", "non-distributable", "dist", "target",
           ".git", "signing", "build", "public-carols", "ami_studio", "replacement-orchestra", "beethoven-fifth"}
INTERNAL = {"docs/distribution.md", "docs/unity-listing.md",
            "docs/distribution-review.md", "docs/codec-and-store-review.md",
            "docs/store-readiness.md", "tools/music_credits.py"}
FORBIDDEN = {".eml", ".msg",
             ".p12", ".pem", ".pfx", ".jks", ".keystore", ".key", ".aab", ".apk", ".dll", ".so",
             ".msi", ".exe", ".flatpak", ".appimage", ".deb", ".unitypackage", ".rar", ".7z"}
SECRET = re.compile(rb"-----BEGIN (?:[A-Z]+ )?PRIVATE KEY-----|\b(?:github_pat_|gh[pousr]_)[\w-]{30,}")
# 소스와 매뉴얼은 공개한다. 설치된 모델, 실행 도구, 가상 환경은 배포 경계에서 거른다.
MODEL_SUFFIXES = {".safetensors", ".ckpt", ".gguf", ".pt", ".pth", ".onnx", ".bin", ".whl", ".tflite"}
MODEL_DIRS = {"checkpoints", ".venv", "huggingface", "ace-step-1.5", "acestep-v15-base"}
CREDIT_PAGES = {"README.md", "README.en.md", "docs/ai-integration.md", "docs/vocal.md", "skills/amigo-musician/SKILL.md", "tools/ci/release-notes.md"}
MODEL_PROGRAMS = {"acemusic", "acemusic.exe", "acemusic-radeon", "acemusic-radeon.exe"}


ACE_REFERENCE = re.compile(
    rb"ace[-_ ](?:flash|lego|music|step)|acemusic\.ai|AMIGO_ACE_(?:FLASH|LEGO)|"
    rb"AMIGO_LEGO_HOME|ACEMUSIC_HOST|ACE[ -]Music|V1[ -]Flash|--ace-worker",
    re.IGNORECASE,
)
LOCAL_SETTINGS = re.compile(rb"AMIGO_ACE_|AMIGO_LEGO_HOME|ACEMUSIC_HOST|--ace-worker|ace[-_]flash|ace[-_]lego", re.I)


def credit_page(path):
    # 언어별 빠른 시작 문서도 원문과 동일한 링크를 요구한다.
    return path.as_posix() in CREDIT_PAGES or (
        path.parent == PurePosixPath("docs/readme") and path.suffix == ".md"
    )


def allows_credit(path, data):
    # 빌드 플래그는 개발 문서에서 설명하고 사용자용 안내에는 출처 링크만 허용한다.
    if path.as_posix() == "README.dev.md":
        return b"[ACE Music](https://acemusic.ai)" in data
    if LOCAL_SETTINGS.search(data):
        return False
    if credit_page(path):
        return b"[ACE Music](https://acemusic.ai)" in data
    if path.as_posix() in {"docs/guide/manual.js", "docs/guide/index.html", "docs/guide/tutorial.html"}:
        return b'href="https://acemusic.ai"' in data
    if path.as_posix() == "docs/guide/terms.json":
        return not ACE_REFERENCE.search(data.replace(b"ACE-Step", b""))
    if path.parent == PurePosixPath("docs/guide/screens") and path.suffix == ".svg":
        return not ACE_REFERENCE.search(data.replace(b"ACE Music", b""))
    return False


def check_model_path(path):
    name = path.name.lower()
    if (path.suffix.lower() in MODEL_SUFFIXES or name in MODEL_PROGRAMS
            or name.endswith((".safetensors.index.json", ".bin.index.json"))
            or any(part.lower() in MODEL_DIRS for part in path.parts)):
        raise ValueError(f"배포에 포함할 수 없는 모델 또는 실행 환경: {path}")


def validate_payload(root):
    if not root.is_dir():
        raise ValueError(f"패키지 경로 없음: {root}")
    for item in root.rglob("*"):
        check_model_path(item.relative_to(root))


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
            check_model_path(path)
            suffix = path.suffix.lower()
            if (path.name in {"AGENTS.md", "AGENTS.override.md"} or path.as_posix() in INTERNAL or path.match("docs/ace-*.md")
                    or path.is_absolute() or ".." in path.parts or PRIVATE.intersection(path.parts)
                    or suffix in FORBIDDEN or path.name.startswith((".env", ".token"))
                    or item.external_attr >> 28 == 10 or item.file_size > 100 * 1024**2):
                raise ValueError(f"공개 불가 경로 또는 크기: {path}")
            data = bundle.read(item)
            if credit_page(path) and b"[ACE Music](https://acemusic.ai)" not in data:
                raise ValueError(f"ACE Music 출처 링크 누락: {path}")
            if SECRET.search(data):
                raise ValueError(f"비공개 키 형식 발견: {path}")
            # 정식 연동 코드와 패키지 설정은 허용하되 설명서의 출처·설정 노출 검사는 유지한다.
            if path.parts[0] == "docs" or suffix in {".md", ".txt"}:
                if ACE_REFERENCE.search(data) and not allows_credit(path, data):
                    raise ValueError(f"공개 문서의 AI 출처 또는 설정 확인 필요: {path}")
            check_media(str(path), hashlib.sha256(data).hexdigest(), approved)
    if approved:
        raise ValueError(f"공개 목록에서 누락됨: {sorted(approved)}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check-payload", action="store_true", help="패키지 디렉터리에 모델이나 실행 환경이 섞였는지 검사")
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    if args.check_payload:
        validate_payload(args.output)
        return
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
