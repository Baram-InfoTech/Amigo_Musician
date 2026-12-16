#!/usr/bin/env python3
"""패키지의 파일 연결을 실제 가져오기/재생 형식 목록에서 만든다."""
import argparse
from pathlib import Path
import re
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
GROUPS = {
    "musician": set("project midi tracker bank soundfont instrument score sample".split()),
    "player": {"project", "midi", "tracker", "module", "playlist"},
    "instrument": {"bank", "image"},
}
NAMES = {"musician": "Musician", "player": "Player", "instrument": "Instrument"}
BANK_MIME = "audio/x-amigo-musician-instruments"
SONG_MIME = "audio/x-amigo-musician-song"
REVISION_MIME = "application/x-amigo-musician-revision"
ALIASES = {
    "audio/midi": ["audio/x-midi", "audio/sp-midi", "application/x-midi"],
    "audio/vnd.wave": ["audio/wav", "audio/x-wav"],
    "audio/x-soundfont": ["application/x-soundfont", "audio/sf2", "audio/sf3"],
    "audio/flac": ["audio/x-flac"],
    "audio/x-opus+ogg": ["audio/opus"],
}
ROWS = [line.split() for line in (ROOT / "packaging/file-types.tsv").read_text().splitlines()
        if line.strip() and not line.startswith("#")]


def formats(app):
    return [(mime, exts) for group, mime, *exts in ROWS if group in GROUPS[app]]


def extensions(app):
    return sorted(ext for _, exts in formats(app) for ext in exts)


def mimes(app):
    return sorted({name for mime, _ in formats(app) for name in (mime, *ALIASES.get(mime, []))})


def desktop(path, app):
    text = path.read_text()
    command = "amigo-" + app + " %F"
    text = re.sub(r"^Exec=.*", lambda _: "Exec=" + command, text, count=1, flags=re.M)
    text = re.sub(r"^MimeType=.*\n", "", text, flags=re.M)
    return text.rstrip() + "\nMimeType=" + ";".join(mimes(app)) + ";\n"


def dolphin_menu(flatpak_id=None):
    # 패키지별 실행 경로만 다르며 파일명 인용과 다중 선택 처리는 KIO에 맡긴다.
    mime = next(mime for group, mime, *exts in ROWS if group == "project" and "amm" in exts)
    actions = [
        ("AmigoOpen", "player", "Open in Amigo Player", "아미고 플레이어에서 열기"),
        ("AmigoEnqueue", "player", "Add to Amigo Player playlist", "아미고 플레이어의 재생목록에 추가하기"),
        ("AmigoEdit", "musician", "Edit in Amigo Musician", "아미고 뮤지션에서 편집하기"),
    ]
    lines = ["[Desktop Entry]", "Type=Service", f"MimeType={mime};",
             "X-KDE-Protocol=file", "X-KDE-Priority=TopLevel",
             "Actions=" + "".join(action + ";" for action, *_ in actions)]
    for action, app, english, korean in actions:
        command = icon = "amigo-" + app
        files = "%F"
        if flatpak_id:
            icon = flatpak_id + (".Player" if app == "player" else "")
            command = f"flatpak run --command={command} --file-forwarding {flatpak_id}"
            files = "@@ %F @@"
        if action == "AmigoEnqueue":
            command += " --enqueue"
            icon = "list-add"
        lines.extend(["", f"[Desktop Action {action}]", f"Name={english}",
                      f"Name[ko]={korean}", f"Icon={icon}", f"Exec={command} {files}"])
    return "\n".join(lines) + "\n"


def mime_database(*, flatpak=False):
    root = ET.Element("mime-info", xmlns="http://www.freedesktop.org/standards/shared-mime-info")
    descriptions = {
        "application/x-amigo-musician-playlist": ("Amigo playlist", "아미고 재생 목록"),
        "audio/x-amigo-musician-module": ("Amigo Musician project", "아미고 뮤지션 프로젝트"),
        BANK_MIME: ("Amigo instrument bank", "아미고 악기 모음"),
        REVISION_MIME: ("Amigo score revision history", "아미고 악보 편집 기록"),
        "audio/x-soundfont": ("SoundFont instrument bank", "사운드폰트 악기 모음"),
        "audio/x-sfz": ("SFZ instrument", "SFZ 악기"),
        "audio/x-amigo-tracker": ("Tracker music module", "트래커 음악 모듈"),
        "application/vnd.recordare.musicxml+xml": ("MusicXML score", "MusicXML 악보"),
        "audio/x-caf": ("Core Audio Format", "Core Audio 음원"),
    }
    if flatpak:
        # 확장자가 없는 상위 형식에만 목록 추가를 연결한다. KDE에서 AMM을 직접
        # 여는 앱보다 먼저 선택되어 더블클릭 동작이 달라지는 것을 막는다.
        descriptions[SONG_MIME] = ("Amigo song", "아미고 곡")
    for mime, (english, korean) in descriptions.items():
        item = ET.SubElement(root, "mime-type", type=mime)
        ET.SubElement(item, "comment").text = english
        ET.SubElement(item, "comment", {"xml:lang": "ko"}).text = korean
        if flatpak and mime == "audio/x-amigo-musician-module":
            ET.SubElement(item, "sub-class-of", type=SONG_MIME)
        if mime in {BANK_MIME, "audio/x-amigo-musician-module"}:
            ET.SubElement(item, "sub-class-of", type="application/zip")
        elif mime == "application/x-amigo-musician-playlist":
            ET.SubElement(item, "sub-class-of", type="text/plain")
        if mime.endswith("+xml"):
            ET.SubElement(item, "sub-class-of", type="application/xml")
        for _, row_mime, *exts in ROWS:
            if mime == row_mime:
                for ext in exts:
                    # 낮은 우선순위는 .ppm 이미지 등 다른 형식의 기존 연결을 보호한다.
                    attr = {"weight": "40"} if mime == "audio/x-amigo-tracker" else {}
                    ET.SubElement(item, "glob", pattern="*." + ext, **attr)
        if mime == "audio/x-amigo-tracker":
            magic = ET.SubElement(item, "magic", priority="60")
            ET.SubElement(magic, "match", type="string", value="PP20", offset="0")
        if mime == REVISION_MIME:
            # 같은 확장자의 AMR 음원과 가중치를 맞추고 파일 헤더로 구분한다.
            ET.SubElement(item, "glob", pattern="*.amr")
            magic = ET.SubElement(item, "magic")
            for signature in (r"AMR\x01", r"AMR\x02"):
                ET.SubElement(magic, "match", type="string", value=signature, offset="0")
    # 배포판에 따라 빠지는 표준 MIME의 확장자도 같은 MIME에 보완한다.
    for mime in ("audio/vnd.wave", "audio/mpeg", "audio/webm"):
        item = ET.SubElement(root, "mime-type", type=mime)
        for _, row_mime, *exts in ROWS:
            if row_mime == mime:
                for ext in exts:
                    ET.SubElement(item, "glob", pattern="*." + ext)
    ET.indent(root, space="  ")
    return '<?xml version="1.0" encoding="UTF-8"?>\n' + ET.tostring(root, encoding="unicode") + "\n"


def android_filters(app):
    def intent(data, actions=("VIEW",)):
        categories = ["DEFAULT"]
        if app == "player" and "VIEW" in actions:
            categories += ["BROWSABLE", "OPENABLE"]
        return ["<intent-filter>",
                *(f'  <action android:name="android.intent.action.{a}"/>' for a in actions),
                *(f'  <category android:name="android.intent.category.{c}"/>' for c in categories),
                *["  <data " + attrs + "/>" for attrs in data], "</intent-filter>"]
    typed = ['android:scheme="content"']
    typed += [f'android:mimeType="{mime}"' for mime in mimes(app)]
    # 일부 문서 제공자는 확장자가 있어도 일반 바이너리 MIME을 돌려준다.
    def name_paths(exts):
        paths = ['android:scheme="content" android:host="*"']
        for ext in sorted({spelling for ext in exts for spelling in (ext, ext.upper())}):
            # API 31부터 pathSuffix가 중간에 점이 여러 개인 파일명도 처리한다.
            # 구버전의 simple-glob은 첫 점에서 멈추므로 흔한 복합 파일명도 등록한다.
            suffix = f'android:pathSuffix=".{ext}"'
            simple = rf'android:pathPattern=".*\\.{ext}"'
            paths += [simple + " " + suffix, rf'android:pathPattern=".*\\..*\\.{ext}"']
        return paths

    filters = intent(typed)
    if app != "player":
        filters += intent(['android:mimeType="application/octet-stream"', *name_paths(extensions(app))])
    else:
        # Files 등은 확장자가 보이지 않는 자체 content URI로 일반 바이너리를 보낸다.
        # 제공자에 상관없이 후보가 되도록 하고, 플레이어에서 표시 이름으로 거른다.
        binary = [f'android:mimeType="{mime}"' for mime in (
            "application/octet-stream", "application/unknown", "application/x-unknown", "binary/octet-stream")]
        filters += intent(['android:scheme="content"', *binary])
        # 파일 관리자가 다른 MIME을 붙여도 경로 끝이 AMM/AML이면 연다.
        # MIME이 아예 없을 때는 Android가 별도의 필터를 요구한다.
        amigo = name_paths(["amm", "aml"])
        filters += intent(['android:mimeType="*/*"', *amigo]) + intent(amigo)
        # '내 파일' 등은 content://media/external/file/123처럼 이름을 감추기도 한다.
        # ZIP이거나 타입 자체가 없는 요청은 지정한 제공자에서만 추가로 받는다.
        hosts = ["downloads", "com.android.providers.downloads.documents", "media",
                 "com.android.providers.media.documents", "com.sec.android.app.myfiles",
                 "com.sec.android.app.myfiles.FileProvider", "com.google.android.apps.nbu.files.provider"]
        providers = ['android:scheme="content"', *(f'android:host="{host}"' for host in hosts)]
        archives = ['android:mimeType="application/zip"', 'android:mimeType="application/x-zip-compressed"']
        filters += intent(providers + archives) + intent(providers)
        # 공유는 URI가 data가 아닌 EXTRA_STREAM에 들어가므로 경로 필터를 쓰지 않는다.
        filters += intent(typed[1:] + binary + archives, ("SEND", "SEND_MULTIPLE"))
    return "\n".join("      " + line for line in filters)


def android(manifest):
    for app, activity in (("instrument", "InstrumentActivity"), ("player", "PlayerActivity")):
        start = manifest.index('android:name=".' + activity + '"')
        end = manifest.index("    </activity>", start)
        first = manifest.index("</intent-filter>", start) + len("</intent-filter>")
        manifest = manifest[:first] + "\n" + android_filters(app) + "\n" + manifest[end:]
    return manifest


def windows(template):
    base = r"Software\Classes"
    exes = {"musician": "StudioExe", "player": "PlayerExe", "instrument": "InstrumentExe"}
    # 탐색기의 이전 중립 언어 캐시(101~103)를 피하고 사용자별 표시 언어를 따른다.
    amm_labels = {"player": 201, "musician": 203}
    other_labels = {"player": 204, "musician": 205}
    for app, title in NAMES.items():
        rows = []
        def add(key, value, name=None):
            attrs = {"Root": "HKLM", "Key": key, "Type": "string", "Value": value}
            if name is not None:
                attrs["Name"] = name
            rows.append(ET.tostring(ET.Element("RegistryValue", attrs), encoding="unicode"))
        cap = rf"Software\Amigo Suite\{title}\Capabilities"
        executable = f'"[#{exes[app]}]"'
        command = executable + ' "%1"'
        add("Software\\RegisteredApplications", cap, "Amigo " + title)
        add(cap, "Amigo " + title, "ApplicationName")
        add(cap, {"musician": "Edit songs and sample instruments", "player": "Play tracker music, MIDI and AMM",
                  "instrument": "Import instruments and touch surface images"}[app], "ApplicationDescription")
        add(cap, executable + ",0", "ApplicationIcon")
        prog = {"musician": "AmigoMusician.Project", "player": "AmigoPlayer.Song",
                "instrument": "AmigoInstrument.Instrument"}[app]
        editable = set(extensions("musician"))
        ids = {ext: ("AmigoPlayer.EditableSong" if app == "player" and ext in editable else prog)
               for ext in extensions(app)}
        verb = {"musician": "edit", "player": "play", "instrument": "open"}[app]
        for prog_id in sorted(set(ids.values())):
            key = base + "\\" + prog_id
            add(key, "Amigo " + title)
            add(key + r"\DefaultIcon", executable + ",0")
            add(key + r"\shell", "open")
            for action in sorted({"open", verb}):
                add(key + rf"\shell\{action}\command", command)
            if prog_id == "AmigoPlayer.EditableSong":
                add(key + r"\shell\edit\command", '"[#StudioExe]" "%1"')
        for ext, prog_id in ids.items():
            add(base + rf"\.{ext}\OpenWithProgids", "", prog_id)
            add(cap + r"\FileAssociations", prog_id, "." + ext)
            # 다른 기본 앱이 선택되어 있어도 Amigo의 작업을 명시적으로 고를 수 있다.
            if app != "instrument":
                key = base + rf"\SystemFileAssociations\.{ext}\shell\Amigo.{verb}"
                labels = amm_labels if ext == "amm" else other_labels
                add(key, f"@[#{exes[app]}],-{labels[app]}", "MUIVerb")
                if ext == "amm":
                    add(key, executable + ",0", "Icon")
                    if app == "player":
                        enqueue = base + r"\SystemFileAssociations\.amm\shell\Amigo.enqueue"
                        add(enqueue, "@[#PlayerExe],-202", "MUIVerb")
                        add(enqueue, executable + ",0", "Icon")
                        add(enqueue + r"\command", executable + ' --enqueue "%1"')
                add(key + r"\command", command)
        marker = "<!-- file associations: " + app + " -->"
        if template.count(marker) != 1:
            raise ValueError(marker)
        template = template.replace(marker, "\n            ".join(rows))
    return template


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--sync", action="store_true")
    modes.add_argument("--check", action="store_true")
    modes.add_argument("--wix", type=Path, metavar="OUTPUT")
    modes.add_argument("--flatpak-mime", type=Path, metavar="OUTPUT")
    args = parser.parse_args()
    linux = ROOT / "packaging/linux"
    if args.flatpak_mime:
        args.flatpak_mime.write_text(mime_database(flatpak=True), encoding="utf-8")
        return
    if args.wix:
        args.wix.write_text(windows((ROOT / "packaging/windows/amigo-musician.wxs").read_text()))
        return
    flatpak_id = ET.parse(linux / "studio.amigo.Musician.metainfo.xml").findtext("id")
    files = {
        linux / "amigo-musician.xml": mime_database(),
        linux / "amigo-amm.desktop": dolphin_menu(),
        linux / "amigo-amm-flatpak.desktop": dolphin_menu(flatpak_id),
    }
    for app in GROUPS:
        path = linux / ("amigo-" + app + ".desktop")
        files[path] = desktop(path, app)
    manifest = ROOT / "android/AndroidManifest.xml"
    files[manifest] = android(manifest.read_text())
    files[ROOT / "android/res/values/player_files.xml"] = (
        '<resources>\n  <string name="player_extensions" translatable="false">'
        + " ".join(extensions("player")) + '</string>\n'
        + '  <string name="player_mimes" translatable="false">'
        + " ".join(mimes("player")) + '</string>\n</resources>\n')
    for path, expected in files.items():
        if not path.exists() or path.read_text() != expected:
            if args.check:
                raise SystemExit(f"{path.name} 파일 연결이 다릅니다. python3 tools/file_associations.py --sync")
            path.write_text(expected)


if __name__ == "__main__":
    main()
