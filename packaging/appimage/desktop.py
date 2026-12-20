"""현재 사용자의 AppImage 등록만 관리한다. 기본 연결과 다른 설치본에는 손대지 않는다."""
import hashlib
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile
from xml.etree import ElementTree as ET

ROOT = Path(__file__).resolve().parent
KO = (os.getenv("LC_ALL") or os.getenv("LC_MESSAGES") or os.getenv("LANG", "")).startswith("ko")


def local(ko, en):
    return ko if KO else en


def command(image):
    # Exec은 셸이 아니다. desktop-entry 문자열과 인수의 두 단계 이스케이프를 분리한다.
    path = str(image)
    if any(ord(c) < 32 for c in path):
        raise ValueError("Invalid AppImage path")
    arg = re.sub(r'(["$`\\])', r'\\\1', path).replace("%", "%%")
    # GIO는 %%를 복원하기 전에 첫 토큰이 실행 파일인지 검사한다.
    # 이 경우에만 env에 실제 경로를 넘긴다. 사용자 입력은 셸로 해석하지 않는다.
    launcher = "/usr/bin/env -- " if "%" in path else ""
    return launcher + '"' + arg.replace("\\", "\\\\") + '"'


def files(app, image):
    key = app + "-appimage"
    icon = key
    exe = command(image)
    desktop = (ROOT / (app + ".desktop")).read_text(encoding="utf-8")
    desktop = desktop.replace("Icon=" + app, "Icon=" + icon).replace("Exec=" + app, "Exec=" + exe)
    desktop += ("Actions=Integration;\n\n[Desktop Action Integration]\n"
                "Name=Desktop integration…\nName[ko]=데스크톱 통합…\n"
                f"Exec={exe} --desktop-integration\n")
    entries = {
        f"applications/{key}.desktop": desktop.encode(),
        f"icons/hicolor/scalable/apps/{icon}.svg": (ROOT / (app + ".svg")).read_bytes(),
    }
    # 각 앱의 MIME 파일을 분리해 한 앱을 해제해도 나머지 앱의 연결이 남는다.
    types = set(re.search(r"^MimeType=(.*)$", desktop, re.M)[1].split(";"))
    mime = ET.parse(ROOT / "mime.xml").getroot()
    ET.register_namespace("", "http://www.freedesktop.org/standards/shared-mime-info")
    for item in list(mime):
        if item.get("type") not in types:
            mime.remove(item)
    entries[f"mime/packages/{key}.xml"] = ET.tostring(mime, encoding="utf-8", xml_declaration=True)
    if app in ("amigo-player", "amigo-musician"):
        names = ["AmigoOpen", "AmigoEnqueue"] if app == "amigo-player" else ["AmigoEdit"]
        parts = (ROOT / "usr/actions.desktop").read_text(encoding="utf-8").strip().split("\n\n")
        header = re.sub(r"^Actions=.*", "Actions=" + ";".join(names) + ";", parts[0], flags=re.M)
        actions = [p for p in parts[1:] if p.splitlines()[0] in
                   [f"[Desktop Action {name}]" for name in names]]
        if len(actions) != len(names):
            raise ValueError("Missing Dolphin action")
        service = "\n\n".join([header, *actions]) + "\n"
        service = service.replace("Icon=" + app, "Icon=" + icon).replace("Exec=" + app, "Exec=" + exe)
        entries[f"kio/servicemenus/{key}.desktop"] = service.encode()
    return entries


def write(path, data, mode):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as f:
        f.write(data)
    os.chmod(f.name, mode)
    os.replace(f.name, path)


def update(base, app, image, remove):
    entries = files(app, image)
    record = base / "amigo-suite" / (app + ".appimage.sha256")
    if record.is_symlink():
        raise ValueError(str(record))
    old = record.read_text().splitlines() if record.exists() else []
    fingerprint = hashlib.sha256(os.fsencode(image)).hexdigest()
    if remove and not old:
        return
    if remove and old[0] != fingerprint:
        raise ValueError(local("현재 등록된 AppImage에서 해제하세요.", "Use the registered AppImage to remove its entries."))
    # 덮어쓰기 전에 모든 경로와 이전 내용을 확인한다. 사용자 편집과 심볼릭 링크를 보호한다.
    hashes = [fingerprint]
    for name, data in entries.items():
        dest = base / name
        checksum = hashlib.sha256(data).hexdigest() + " " + name
        hashes.append(checksum)
        if dest.is_symlink() or (dest.exists() and
                hashlib.sha256(dest.read_bytes()).hexdigest() + " " + name not in old):
            raise ValueError(local("다른 파일이 있습니다. ", "Unmanaged or modified file: ") + str(dest))
    for name, data in entries.items():
        dest = base / name
        if remove:
            dest.unlink(missing_ok=True)
        else:
            write(dest, data, 0o755 if name.startswith("kio/") else 0o644)
    if remove:
        record.unlink()
    else:
        write(record, ("\n".join(hashes) + "\n").encode(), 0o600)
    for tool, folder in [("update-mime-database", "mime"), ("update-desktop-database", "applications")]:
        if shutil.which(tool):
            subprocess.run([tool, str(base / folder)], check=True)
        else:
            print(local("연결 정보 갱신 도구가 없습니다. ", "Missing cache utility: ") + tool, file=sys.stderr)


def main(mode):
    app = (ROOT / "app-name").read_text().strip()
    base = Path(os.getenv("XDG_DATA_HOME") or Path.home() / ".local/share")
    image = Path(os.environ["APPIMAGE"]).resolve(strict=True)
    if not base.is_absolute():
        raise ValueError("XDG_DATA_HOME must be absolute")
    remove = mode == "--unintegrate"
    if mode == "--desktop-integration":
        remove = any((base / name).read_bytes() == data for name, data in files(app, image).items()
                     if name.startswith("applications/") and (base / name).is_file())
        question = (local("이 계정의 앱 메뉴와 파일 연결에서 이 AppImage를 제거할까요? 파일은 유지됩니다.",
                          "Remove this AppImage from your menu and file associations? The file will be kept.")
                    if remove else local("이 계정의 앱 메뉴와 ‘다른 앱으로 열기’에 이 AppImage를 등록할까요?",
                                         "Add this AppImage to your applications menu and Open With?"))
        title = "Amigo " + app.split("-")[1].title()
        if shutil.which("kdialog"):
            dialog = ["kdialog", "--title", title, "--yesno", question]
        elif shutil.which("zenity"):
            dialog = ["zenity", "--question", "--title", title, "--text", question]
        else:
            sys.exit("Use --integrate or --unintegrate")
        if subprocess.run(dialog).returncode:
            return
    update(base, app, image, remove)
    print(local("등록 해제 완료", "Desktop entries removed") if remove else local("등록 완료", "Desktop entries installed"))


if __name__ == "__main__":
    try:
        main(sys.argv[1])
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        sys.exit(str(exc))
