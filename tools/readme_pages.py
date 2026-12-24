"""앱 안내서의 공통 구조. 언어에 따라 내용이나 링크가 사라지지 않도록 한 번만 정의한다."""
from collections import Counter
from html import escape
import json
from pathlib import Path
import re
import unicodedata

ROOT = Path(__file__).resolve().parents[1]
LOCALES = ROOT / "docs/readme/locales"
SITE = "https://baram-infotech.github.io/Amigo_Musician/"
REPO = "https://github.com/Baram-InfoTech/Amigo_Musician"
SLOTS = re.compile(r"\{[a-z]+\}")


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"Duplicate README key: {key}")
        result[key] = value
    return result


def catalogs(languages):
    expected = {code for code, _ in languages}
    paths = {p.stem: p for p in LOCALES.glob("*.json")}
    if mismatch := expected ^ paths.keys():
        raise ValueError(f"README locales: {sorted(mismatch)}")
    # Python과 검수 도구가 함께 읽는 표준 JSON. 중복 키도 조용히 덮어쓰지 않는다.
    data = {code: json.loads(path.read_text(encoding="utf8"), object_pairs_hook=unique)
            for code, path in paths.items()}
    validate(data)
    return data


# 한 줄이 번역되어 있어도 저장 형식이나 단축키가 빠지면 그대로 따라 할 수 없다.
REQUIRED = {
    "version": ("AMI", "AMM", "0.2.0", "0.1.4"),
    "windows": ("64", "MSI", "ZIP"), "linux": ("PPA", "DEB", "Flatpak"), "android": ("APK",),
    "beat": ("F8", "Studio Kit", "16", "C2", "D2", "13"), "chords": ("Studio Piano", "Am"),
    "flash": ("5", "A"), "clips": ("Ctrl",), "synth": ("FM",), "terms": ("MIT",),
    "export": ("MP3", "WAV", "FLAC", "Ogg"), "route": ("Studio Kit",),
    "player": ("MIDI", "MOD", "XM", "S3M", "IT", "AMM"), "playlist": ("AML",),
    "delete": ("AMR", "AMM"), "undo": ("Ctrl+Z",), "download": ("GitHub",),
}


def validate(data):
    ko = data["ko"]
    if not isinstance(ko, dict) or not all(isinstance(v, str) for v in ko.values()):
        raise ValueError("ko: expected a README object with string values")
    # 영어 대체 문구 대조보다 먼저 모든 언어의 키 집합을 검사한다.
    for lang, row in data.items():
        if not isinstance(row, dict):
            raise ValueError(f"{lang}: expected a README object")
        if mismatch := row.keys() ^ ko.keys():
            raise ValueError(f"{lang}: README key mismatch: {sorted(mismatch)}")
    for lang, row in data.items():
        for key, text in row.items():
            source = ko[key]
            if (not isinstance(text, str) or not text.strip() or text != text.strip()
                    or re.search(r"[\n\r<>|{}\[\]`*]", SLOTS.sub("", text))
                    or Counter(SLOTS.findall(text)) != Counter(SLOTS.findall(source))):
                raise ValueError(f"{lang}: invalid README text or placeholders: {key}")
            for token in REQUIRED.get(key, ()):
                if token not in text:
                    raise ValueError(f"{lang}: missing {token} in {key}")
            # 일본어 등은 횟수도 숫자로 쓴다. 원문의 필수 수치가 빠진 경우만 거부한다.
            if key in ("beat", "windows", "flash"):
                if Counter(re.findall(r"[0-9]+", source)) - Counter(re.findall(r"[0-9]+", text)):
                    raise ValueError(f"{lang}: missing numbers in {key}")
            if lang != "ko" and re.search("[가-힣]", text):
                raise ValueError(f"{lang}: untranslated Korean: {key}")
            if lang not in ("ko", "en") and len(source) > 18 and text == data["en"][key]:
                raise ValueError(f"{lang}: English fallback: {key}")


def table(rows):
    # 한글과 전각 문자의 표시 폭을 고려해 원본 Markdown의 구분선을 맞춘다.
    def width(value):
        return sum(2 if unicodedata.east_asian_width(c) in "FW" else 1
                   for c in value if not unicodedata.combining(c))
    widths = [max(3, *map(width, col)) for col in zip(*rows, strict=True)]
    result = ["| " + " | ".join(value + " " * (w - width(value))
                                for value, w in zip(row, widths)) + " |" for row in rows]
    result.insert(1, "|" + "|".join("-" * (w + 2) for w in widths) + "|")
    return "\n".join(result)


def path_for(code):
    return {"ko": "README.md", "en": "README.en.md"}.get(code, f"docs/readme/{code}.md")


def readmes(pack, songs, version, videos):
    languages = pack["languages"]
    data = catalogs(languages)
    index = [f"# Amigo Suite · {version}", "", "[ACE Music](https://acemusic.ai) V1 Flash", ""]
    for i, (code, native) in enumerate(languages):
        path = path_for(code)
        link = Path(path).name if "/" in path else f"../../{path}"
        index.append(f"- [{native}]({link}) · {data[code]['intro']}")
        yield path, render(pack, songs, data[code], version, videos, code, i - 1)
    yield "docs/readme/README.md", "\n".join(index) + "\n"


def render(pack, songs, row, version, videos, code, column):
    base = "../" * len(Path(path_for(code)).parent.parts)
    # 악기 카탈로그와 개인정보 처리방침은 한국어·영어 두 언어만 제공한다.
    policy = "ko" if code == "ko" else "en"
    manual = f"{SITE}index.html?lang={code}"
    tutorial = f"{SITE}tutorial.html?lang={code}"
    search = f"{SITE}instruments.html?lang={policy}"
    privacy = f"{SITE}privacy.html?lang={policy}#{policy}"
    sample = songs["locales"][code]
    titles = {file: pair[0 if code == "ko" else 1] for file, pair in songs["titles"].items()}
    course = pack["performance"][code]
    used = set()

    def t(key, **values):
        used.add(key)
        return row[key].format(**values)

    def local(key, group="strings"):
        if code == "ko":
            return key
        value = pack[group][key][column]
        if not value or not value.strip():
            raise ValueError(f"{code}: missing {group} entry {key}")
        return value

    def menu(*keys):
        labels = [local(k) for k in keys]
        # 다른 언어로 잘못 바꿨을 때도 찾을 수 있게 앱에 병기된 영문을 유지한다.
        if keys[-1] == "언어" and labels[-1] != "Language":
            labels[-1] += " / Language"
        return "`" + " → ".join(labels) + "`"

    def article(title):
        return local(pack["articles"][title], "prose")

    def link(key, url):
        return f"[{t(key)}]({url})"

    def file(key, path):
        return link(key, base + path)

    def exercise(number):
        title, summary, action, result = course[number]
        return [f"### [{title}]({manual}#learn-{number})", summary, action + " " + result]

    def numbered(*rows):
        return "\n".join(f"{n}. {row}" for n, row in enumerate(rows, 1))

    def app_name(app):
        if code == "ko":
            return "아미고 " + {"Musician": "뮤지션", "Player": "플레이어", "Instrument": "인스트루먼트"}[app]
        return "Amigo " + app

    def app_heading(app, platforms):
        return f'<a name="{app.lower()}"></a>\n\n## {app_name(app)}\n\n**{platforms}**'

    def video(name, width, song):
        app, _, duration = videos[name]
        url = f"{manual}#demo-{app.lower()}"
        folder = "docs/guide/videos/"
        path = f"{folder}Amigo{name}.mp4"
        size = (ROOT / path).stat().st_size / 1048576
        label = f"{t('watch')} · {titles[song]} ({duration})"
        return f"""<a href="{url}">
  <picture>
    <source media="(prefers-reduced-motion: reduce)" srcset="{base}{folder}{name}.svg">
    <img src="{base}{folder}{name}-preview.webp" width="{width}" alt="{escape(label)}">
  </picture>
</a>

[{label}]({url}) · [MP4 · {size:.1f} MiB]({base}{path})"""

    lang_links = [f"**{native}**" if code == lang else f"[{native}]({base}{path_for(lang)})"
                  for lang, native in pack["languages"][:2]]
    lang_links.append(file("languages", "docs/readme/README.md"))
    if code not in {"ko", "en"}:
        lang_links.append(f"**{dict(pack['languages'])[code]}**")
    # 상단 링크와 설치 안내
    parts = [f"# {t('title')} · {version}", " · ".join(lang_links), t("intro"), t("version"),
             " · ".join([link("get", REPO + "/releases"), link("take", "#first-take"),
                         file("playing", "docs/playing.md"), file("screens", "docs/screenshots/README.md")]),
             " · ".join([link("guide", manual), link("tutorial", tutorial), link("search", search),
                         link("privacy", privacy)]),
             " · ".join([file("code", "LICENSE"), file("music", "MUSIC.md"),
                         file("fonts", "assets/Korean-font-LICENSE.txt")]),
             f"## {t('which')}",
             "\n".join(f"- [{app_name(app)}](#{app.lower()}) — {t(key)}"
                       for app, key in [("Musician", "compose"), ("Instrument", "touch"), ("Player", "listen")]),
             f"## {t('install')}", t("systems"),
             f"- **Windows 10/11** — {t('windows')}\n- **Linux** — {t('linux')}\n- **Android 8+** — {t('android')}",
             "### Ubuntu 24.04 / 26.04 LTS · amd64 (x86-64)",
             "[Launchpad PPA](https://launchpad.net/~baram-infotech/+archive/ubuntu/amigo) — " + t("ppa"),
             "```sh\nsudo add-apt-repository ppa:baram-infotech/amigo\nsudo apt update\nsudo apt install amigo-suite\n```",
             t("ppaHelp", add="`add-apt-repository`", update="`sudo apt update`",
               deps="`sudo apt install software-properties-common`"),
             t("updates", policy="`apt policy amigo-suite`"),
             f"### {t('single')} · AppImage x86_64", t("image")]
    image = f"Amigo-Player-{version}-x86_64.AppImage"
    parts.extend([f"```sh\nchmod +x {image}\n./{image} --desktop-integration\n```",
                  t("integrate", on="`--integrate`", off="`--unintegrate`") + " " + file("fuse", "README.dev.md#linux-appimage"),
                  f"## {t('locale')}", t("auto"),
                  f"- **{app_name('Musician')}** — {menu('설정', '언어')}\n"
                  f"- **{app_name('Player')}** — {t('gesture')} → {menu('언어')}\n"
                  f"- **{app_name('Instrument')}** — {t('library')}",
                  t("names")])

    parts.extend([app_heading("Musician", "Linux · Windows"),
                  t("channels"), f"[ACE Music](https://acemusic.ai) · [{t('ai')}](#ai)",
                  video("Timeline", 840, "jingle-bells-banjo-steel.amm"),
                  '<a name="first-take"></a>', f"### {t('take')}",
                  f"[First Light · AMM]({base}examples/first-light.amm) · {link('tutorial', tutorial)}",
                  "\n".join(f"{i}. **{local(title, 'prose')}** — {local(text, 'prose')}"
                            for i, (title, text) in enumerate(pack["steps"], 1)),
                  f"### {t('studio')}", menu("파일", "새 곡") + " · Studio Kit / Studio Piano",
                  numbered(t("beat", compose=menu("작곡 도구")), t("chords"), t("clips"),
                           t("audio"), t("synth"), t("mix")),
                  " · ".join(f"[{local(key)}]({manual}#studio-{n})"
                             for n, key in enumerate(['작곡 도구', '편곡', '신디사이저'], 1)),
                  f"### {local('악기')} · {local('믹서')}",
                  article("악기 모음 가져오기"), article("킥이 울릴 때 베이스 줄이기")])
    # 라이브 실습의 설명과 주의점은 매뉴얼의 같은 절에서 함께 가져온다.
    for number in (1, 2, 3, 5, 6, 7, 8):
        parts.extend(exercise(number))
        if number == 5:
            parts.append(f"[{course[9][0]}]({manual}#learn-9) · [Godot · Unity · Unreal]({base}engines/README.md)")
    parts.extend(['<a name="ai"></a>', f"### {t('ai')}", t("optional", setup="`AI → " + local("설치 및 연결…") + "`"),
                  "[ACE Music](https://acemusic.ai) V1 Flash — " + t("flash",
                      cli="[CLI](https://github.com/ACE-Music/ACE-Music-V1-Flash/releases)",
                      license="[Community License](https://huggingface.co/ACE-Music/ACE-Music-V1-Flash/blob/main/LICENSE)",
                      install=menu("이 기기에 Flash 설치"), start=menu("서비스 시작 / 연결")),
                  "**Lego** — " + t("lego", step="[ACE-Step 1.5](https://github.com/ACE-Music/ACE-Step-1.5)",
                                   base=link("base", "https://huggingface.co/ACE-Music/acestep-v15-base")),
                  t("terms") + f" [AI · MCP]({base}docs/ai-integration.md)",
                  f"### {t('save')}", t("export", export=menu("파일", "오디오 내보내기…"),
                                        song=menu("전체 곡"), mix=menu("전체 믹스")),
                  article("파트 악보 인쇄"),
                  " · ".join(f"[{local(label)}]({base}docs/playing.md#{anchor})" for label, anchor in [
                      ("건반", "pc-키보드-연주"), ("음표 편집", "타임라인-탐색"), ("가사", "곡-정보와-가사"), ("믹서", "믹서와-곡선-편집")])])

    parts.extend([app_heading("Instrument", "Android · Linux · Windows"),
                  t("surface"), f"![{t('drums')}]({base}docs/screenshots/instrument-drums.png)",
                  f"### {t('pair')}",
                  numbered(t("connect", accept=menu("입력 장치", "연결 열기"), pair=menu("뮤지션에 연결")),
                           t("confirm", approve=menu("연결 승인")),
                           t("route", zones=menu("입력 장치", "영역 편집…"),
                             target=menu("연주 대상"), apply=menu("적용")),
                           t("record", perform=menu("연주"))),
                  t("browser"), *exercise(4),
                  f"[{local('악기')}]({base}docs/playing.md#터치-악기) · [{local('입력 장치')}]({base}docs/playing.md#여러-장치로-합주하기)"])

    parts.extend([app_heading("Player", "Android · Linux · Windows"),
                  t("player", track=f"[{titles['parallax-postcard.amm']}]({base}samples/modules/parallax-postcard.amm)"),
                  video("Player", 610, "bayshore-2200.amm"), article("재생 목록으로 묶기"),
                  t("playlist"), t("gesture") + " → " + menu("재생 목록 저장…"), t("lock"),
                  f"## {sample['heading']}", sample["intro"]])

    items = []
    for name, title in titles.items():
        size = songs["sizes"][name]
        display = f"{size} B" if size < 100_000 else f"{size / 1_000_000:.1f} MB"
        items.append(f"- [{title}]({base}samples/modules/{name}) ({display}) — {sample[name]}")
    parts.extend(["\n".join(items), f"[{sample['credits']}]({base}MUSIC.md)",
                  f"## {t('files')}", table([
                      (t("file"), t("purpose"), t("keep")), ("AMM", t("song"), t("linked")),
                      ("AMI", t("bank"), t("folders")), ("AML", t("list"), t("paths")),
                      ("AMR", t("history"), t("restore"))]),
                  "> " + t("delete"), t("embed", embed=menu("파일", "음원 내장 사본 저장…")),
                  f"## {t('help')}", "- " + t("silent") + " " + article("연주가 들리지 않을 때")
                  + "\n- " + article("Android에서 다운로드한 곡 듣기")
                  + "\n- " + t("undo", history=menu("기록", "편집 기록")) + "\n- " + t("download"),
                  f"## {t('learn')}",
                  f"- {link('guide', manual)} — {t('manual')}\n- {link('tutorial', tutorial)} — {t('animation')}\n- {link('search', search)} — {t('find')}",
                  t("offline", zip=link("source", REPO + "/archive/refs/heads/main.zip"), folder="`docs/guide`",
                    index="`index.html`", tutorial="`tutorial.html`", search="`instruments.html`"),
                  link("privacy", privacy) + " · " + file("dev", "README.dev.md")])

    if unused := row.keys() - used:
        raise ValueError(f"{code}: unused README keys: {sorted(unused)}")
    text = "\n\n".join(parts) + "\n"
    if code in pack["rtl"]:
        # HTML에서 쓰는 양방향 제어 문자는 소스 보안 경고를 유발한다.
        # 문단과 명령의 방향을 명시하고 예제 값은 코드로 구분한다.
        text = re.sub("\u2068([^\u2069]+)\u2069", r"`\1`", text)
        text = re.sub(r"(?ms)^```sh\n.*?^```", r'<div dir="ltr">\n\n\g<0>\n\n</div>', text)
        text = '<div dir="rtl">\n\n' + text + '\n</div>\n'
    return text
