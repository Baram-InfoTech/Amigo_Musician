#!/usr/bin/env python3
"""Create the multilingual static handbook and its redistributable downloads."""
from argparse import ArgumentParser
from html import escape
import hashlib
import json
from public_source import LOCK, MEDIA, check_media, read_approvals
import re
import xml.etree.ElementTree as ET
from base64 import b64encode
from pathlib import Path
from shutil import copyfile

from release_contacts import address
from release_version import Release

ROOT = Path(__file__).resolve().parents[1]
GUIDE = ROOT / "docs/guide"
VERSION = Release.read((ROOT / "release.toml").read_text(encoding="utf8")).version
PAGES = ("index.html", "tutorial.html")
SCRIPTS = ("guide.js", "steps.js", "screens.js", "workshop.js", "production.js", "performance.js", "manual.js", "tutorial.js")
# 원본 녹화는 배포하지 않는다. 아래에 명시한 웹용 MP4만 Pages로 복사한다.
VIDEOS = {
    "Timeline": ("Musician", 643, "1:03"),
    "Player": ("Player", 597, "3:39"),
}


def poster(name):
    data = (GUIDE / "videos" / f"{name}.webp").read_bytes()
    return "data:image/webp;base64," + b64encode(data).decode("ascii")


def preview_svg(name, app, height, duration):
    """README에서 외부 이미지 요청 없이 보이는 재생 버튼과 시간 배지를 그린다."""
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="960" height="{height}" viewBox="0 0 960 {height}">
<title>Amigo {app} · Linux · {duration}</title>
<image href="{poster(name)}" width="960" height="{height}"/>
<g transform="translate(480 {height // 2})">
  <circle r="55" fill="#21182c" fill-opacity=".88" stroke="#ffb455" stroke-width="3"/>
  <path d="M-13-23 24 0-13 23Z" fill="#ffb455"/>
</g>
<g transform="translate(846 {height - 65})">
  <rect width="94" height="44" rx="9" fill="#191220" fill-opacity=".94"/>
  <text x="47" y="30" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="24" fill="white">{duration}</text>
</g>
</svg>
'''


def video_templates():
    # 미리보기만 HTML에 포함한다. 스크립트가 화면을 그리기 전에는 MP4를 열지 않는다.
    tags = []
    for name, (app, height, duration) in VIDEOS.items():
        src = f"videos/Amigo{name}.mp4"
        size = (GUIDE / src).stat().st_size / 1048576
        # 녹화 창에서 긴 가사가 잘려도 한국어 자막을 켜면 한 줄 전체를 읽을 수 있다.
        # 로컬 HTML에서도 열리도록 자막은 별도 네트워크 요청 없이 포함한다.
        track = ""
        if app == "Musician":
            cues = b64encode((GUIDE / "videos/Timeline.ko.vtt").read_bytes()).decode("ascii")
            track = (f'<track kind="subtitles" srclang="ko" label="한국어" '
                     f'src="data:text/vtt;base64,{cues}">')
        tags.append(f'<video controls playsinline preload="none" width="960" height="{height}" '
                    f'data-app="{app}" data-duration="{duration}" data-size="{size:.1f} MiB" '
                    f'poster="{poster(name)}" src="{src}">{track}</video>')
    return "\n".join(tags)


# 전체 samples 폴더에는 용도가 다른 음원이 있다. 출처·이용 조건을 확인한 파일만 공개한다.
DOWNLOADS = (
    "examples/first-light.amm",
    "examples/linked/first-light.amm",
    "examples/linked/first-light.ami",
    "LICENSE",
    "MUSIC.md",
    "examples/listen.aml",
    "engines/Samples/ArcadeBand.ami",
    "engines/Samples/DiscoShark.txt",
    "engines/Samples/HopscotchHeights.txt",
    "samples/instruments/Amigo-Tracker-Originals.ami",
)


def compile_prose(catalog, pack, scripts):
    """한국어 원문과 용어 위치를 대조하고, 모든 언어의 긴 설명을 정적 HTML용으로 만든다."""
    source = "\n".join(scripts)
    locales = [code for code, _ in pack["languages"][1:]]
    # 짧은 메뉴명과 긴 본문을 구분한다. 본문이 바뀌면 기존 요약으로 되돌아가지 않는다.
    literal = r"'((?:[^'\\]|\\.)*)'"
    items = re.findall(r"\bitem\(\s*" + r"\s*,\s*".join([literal] * 4), source)
    pins = re.findall(r"\[\d+,\s*\d+,\s*" + literal, source)
    phrases = re.findall(r"\btr\(\s*" + literal, source)
    required = {key for title, _, body, _ in items for key in (title, body)}
    required.update(pins)
    # 작곡 실습은 매뉴얼과 튜토리얼에서 같은 원문을 참조한다.
    studies = re.findall(r"\['[a-z-]+', " + literal + r"\]", scripts[SCRIPTS.index("production.js")])
    if not studies:
        raise ValueError("Missing production exercises")
    required.update(studies)
    required.update(key for key in phrases if len(key) > 18 and re.search("[가-힣]", key))
    # 짧은 실습 제목과 확인 문구도 본문과 같은 방식으로 검증한다.
    tutorial = re.search(r"function lessons\(.*?function at\(", source, re.S)
    if tutorial:
        required.update(re.findall(r"\btr\(\s*" + literal, tutorial[0]))
    if not items or not pins or not tutorial:
        raise ValueError("Missing manual articles, tutorial or screenshot captions")
    labels = catalog["labels"]
    if any(set(row) != set(locales) or not all(row.values()) for row in labels.values()):
        raise ValueError("Incomplete guide labels")
    result = {}
    for key, entry in catalog["entries"].items():
        if key not in source:
            raise ValueError(f"Stale Korean source in prose.json: {key}")
        if set(entry) != {"args", *locales}:
            raise ValueError(f"Check language codes in prose.json: {key}")
        result[key] = []
        for column, lang in enumerate(locales):
            def label(match):
                name = match[1]
                if name in labels:
                    return labels[name][lang]
                values = pack["strings"].get(name, [])
                if len(values) != len(locales) or not values[column]:
                    raise ValueError(f"{lang}: missing menu label {name} in {key}")
                return values[column].strip()

            lines = entry[lang]
            if not lines or len(lines) != len(entry["args"]):
                raise ValueError(f"{lang}: incomplete explanation for {key}")
            sentences = []
            for n, (line, args) in enumerate(zip(lines, entry["args"]), 1):
                # 어순은 언어에 따라 다르다. 같은 문장 안에서 각 예시를 정확히 한 번 쓴다.
                tokens = sorted(map(int, re.findall(r"\{(\d+)\}", line)))
                if not line.strip() or tokens != list(range(len(args))) or re.search(
                    r"[{}<>가-힣]", re.sub(r"\{\d+\}", "", line)
                ):
                    raise ValueError(f"{lang}: invalid sentence {n} in {key}")
                if lang != "en" and line == entry["en"][n - 1] and len(line.split()) >= 6:
                    raise ValueError(f"{lang}: untranslated sentence {n} in {key}")
                values = [re.sub(r"\{([^{}]+)\}", label, arg) for arg in args]
                if lang in pack["rtl"]:
                    values = ["\u2068" + v + "\u2069" for v in values]
                sentences.append(line.format(*values))
            result[key].append(("" if lang in {"ja", "zh-Hans", "zh-Hant", "nan", "yue"} else " ").join(sentences))
    if missing := required - result.keys():
        raise ValueError(f"Missing full translations: {sorted(missing)}")
    return result


def compile_figure_labels(catalog, pack, sources, used):
    """벡터 화면의 문구를 앱 번역과 대조한다. 조합 문구는 문서 빌드 때 한 번만 만든다."""
    locales = [code for code, _ in pack["languages"][1:]]
    words = pack["strings"]
    labels = {}
    for key, row in catalog["terms"].items():
        if set(row) != set(locales) or not all(value.strip() for value in row.values()):
            raise ValueError(f"Incomplete figure label: {key}")
        labels[key] = [row[code] for code in locales]

    def resolve(match):
        key, _, letter = match[1].partition(":")
        values = labels.get(key, words.get(key))
        if not values or len(values) != len(locales) or not all(values):
            raise ValueError(f"Missing figure label: {key}")
        value = values[column]
        if letter:
            if value.count("%") != 1:
                raise ValueError(f"Missing key in row label: {value}")
            return value.replace("%", letter)
        return value

    for key, pattern in catalog["patterns"].items():
        labels[key] = []
        for column in range(len(locales)):
            labels[key].append(re.sub(r"\{([^{}]+)\}", resolve, pattern))

    for scene, svg in sources.items():
        root = ET.fromstring(svg)
        title = root.findtext("{*}title")
        if not title:
            raise ValueError(f"Missing SVG title: {scene}")
        keys = {title.split(" · ")[0]}
        keys.update(node.text for node in root.findall(".//{*}text") if node.text)
        for key in keys:
            if key in labels or not re.search("[가-힣]", key):
                continue
            row = words.get(key, [])
            if len(row) != len(locales) or not all(row):
                raise ValueError(f"Missing SVG translation: {scene} / {key}")
            used.add(key)
    return labels


def render_page(name, terms, songs):
    """체크아웃과 Pages에서 같은 화면을 쓰도록 페이지마다 글꼴과 그림을 한 번만 넣는다."""
    def read(path):
        return (GUIDE / path).read_text(encoding="utf-8").rstrip()

    styles = [read("guide.css")]
    for family in ("KeyKR", "KeyUI", "KeyMono"):
        font = (GUIDE / "fonts" / f"{family}.woff2").read_bytes()
        data = b64encode(font).decode("ascii")
        styles.append(f"@font-face{{font-family:{family};font-display:block;"
                      f"src:url(data:font/woff2;base64,{data}) format('woff2')}}")
    # 앱과 중복되는 문구는 실제로 사용하는 행만 내장한다. 엄격한 JSON은 Rust, Java와 공유한다.
    scripts = [read(filename) for filename in SCRIPTS]
    pack = {**terms, "version": VERSION, "songs": songs, "strings": {key: row.copy() for key, row in terms["strings"].items()}}
    # 앱에 영어만 남은 전문어에는 설명서 전용 번역을 사용한다. 앱에서 번역이 채워지면 그 표현이 우선한다.
    codes = [code for code, _ in pack["languages"][1:]]
    for key, translations in json.loads(read("glossary.json")).items():
        row = pack["strings"][key]
        for code, term in translations.items():
            index = codes.index(code)
            if not term.strip() or code == "en":
                raise ValueError(f"Invalid glossary entry: {code} / {key}")
            if row[index] == row[0]:
                row[index] = term
    pack["prose"] = compile_prose(json.loads(read("prose.json")), pack, scripts)
    used = set(re.findall(r"['\"]([^'\"\n]+)['\"]", "\n".join(scripts)))
    # 번역된 메뉴 이름으로 모든 절과 캡처 설명을 조립한다. 오탈자가 영어로
    # 조용히 대체되지 않도록 실제로 쓰는 용어와 동작을 빌드 시 검증한다.
    for source in ("details", "actions"):
        pack[source] = json.loads(read(source + ".json"))
    locales = {code for code, _ in pack["languages"][2:]}
    if set(pack["actions"]) != locales:
        raise ValueError("Missing handbook locales")
    # 애니메이션·캡션에 쓰인 중괄호 안의 메뉴도 앱 언어팩에서 가져온다.
    used.update(re.findall(r"\{([가-힣][^{}\n]*)\}", read("steps.js")))
    for section, lines in pack["details"].items():
        if len(lines) < 3:
            raise ValueError(f"Incomplete quick reference for {section}")
        for index, line in enumerate(lines):
            for label in re.findall(r"\{([^{}]+)\}", line):
                translations = pack["strings"].get(label, [])
                if len(translations) != len(locales) + 1 or not all(translations):
                    raise ValueError(f"Missing handbook label {label}")
                used.add(label)
            op, _, arg = line.partition(" ")
            for lang, actions in pack["actions"].items():
                if index:
                    if not arg or (op != "raw" and actions.get(op, "").count("@") != 1):
                        raise ValueError(f"{lang} invalid instruction {line}")
                for key in re.findall(r"\$(\w+)", line):
                    if not actions.get(key) or "@" in actions[key]:
                        raise ValueError(f"{lang} invalid term {key}")
    scenes = dict.fromkeys(re.findall(r"{{screen:(\w+)}}", "".join(read(f + ".in") for f in PAGES)))
    drawings = {scene: read(f"screens/{scene}.svg") for scene in scenes}
    pack["figures"] = compile_figure_labels(json.loads(read("screen-labels.json")), pack, drawings, used)
    pack["strings"] = {k: v for k, v in pack["strings"].items() if k in used}
    # 실습 번호는 번역과 분리하고 예제의 입력값·API 표기는 원문에 맞춘다.
    course = json.loads(read("performance.json"))
    if set(course) != {code for code, _ in pack["languages"]}:
        raise ValueError("Missing performance language")
    for lang, rows in course.items():
        if len(rows) != 10 or any(len(row) != 4 or not all(s.strip() for s in row) for row in rows):
            raise ValueError(f"Incomplete performance chapter: {lang}")
        for i, tokens in {
            1: ("4/4", "6/8"), 5: ("0.6", "0.7", "Linear", "Ease", "✦"),
            6: ("50", "100"), 7: ("HPSS", "{model}", "10"),
            8: ("AMI", "AMM", "AML", "SHA-256", "GitHub", "Disco Shark", "ArcadeBand"),
            9: ("stage.amm", "Explore", "Battle", "Gain", "Balance", "Intensity", "Accent"),
        }.items():
            for token in tokens:
                if token not in " ".join(rows[i]):
                    raise ValueError(f"Missing {token} in {lang} exercise {i}")
        if "{model}" not in rows[7][3]:
            raise ValueError(f"Missing model choice in {lang}")
        rows[7][0:3] = [s.replace("{model}", "ACE-Step Base") for s in rows[7][:3]]
        rows[7][3] = rows[7][3].replace("{model}", "ACE-Step")
    pack["stemModel"] = "ACE-Step"
    pack["performance"] = course
    pack["lessons"] = json.loads(read("lessons.json"))
    if set(pack["lessons"]) != {code for code, _ in pack["languages"][2:]} or any(
        len(row) != 10 or not all(row) for row in pack["lessons"].values()
    ):
        raise ValueError("Each additional language needs two titles and eight lessons")
    # 기존 짧은 단계별 요약은 본문으로 쓰지 않는다. 탐색 메뉴의 두 제목만 필요하다.
    pack["lessons"] = {code: row[:2] for code, row in pack["lessons"].items()}
    data = json.dumps(pack, ensure_ascii=False, separators=(",", ":")).replace("<", r"\u003c")
    scripts.insert(0, "const handbook = " + data + ";")
    # 화면을 DOM에서 가져오는 스크립트는 정적 갤러리를 모두 읽은 뒤 실행한다.
    parts = {
        "credit": '<a class="music-credit" dir="ltr" href="https://acemusic.ai">ACE Music</a>',
        "styles": "<style>\n" + "\n".join(styles) + "\n</style>",
        "logo": read("mark.svg").replace("<svg ", '<svg width="34" height="34" aria-hidden="true" ', 1),
        "licenses": escape(read("fonts/NOTICE.txt")),
        "scripts": "\n".join(f"<script>\n{script}\n</script>" for script in scripts),
    }

    def insert(match):
        key = match[1]
        if key == "videos":
            return video_templates()
        if key.startswith("screen:"):
            scene = key.split(":")[1]
            svg = drawings[scene]
            return svg.replace("<svg ", f'<svg data-screen="{scene}" ', 1)
        return parts[key]

    # 기존 두 진입점 각각에 다른 화면의 그림도 넣어 한 파일만 복사해도 동작하게 한다.
    template = read(name + ".in")
    extra = "".join("{{screen:" + scene + "}}" for scene in scenes if "{{screen:" + scene + "}}" not in template)
    template = template.replace("{{scripts}}", '<template id="extra">' + extra + '</template>{{scripts}}')
    return re.sub(r"{{([a-z:]+)}}", insert, template) + "\n"


def guide_terms():
    """문서가 참조하는 용어만 저장한다. 앱이 다른 버전인 체크아웃도 독립 빌드할 수 있다."""
    source = ROOT / "android/assets/languages.js"
    if not source.is_file():
        return json.loads((GUIDE / "terms.json").read_text(encoding="utf8"))
    raw = source.read_text(encoding="utf8").strip()
    pack = json.loads(raw.removeprefix("window.AmigoPacks = ").removesuffix(";"))
    paths = [GUIDE / name for name in (*SCRIPTS, "details.json", "prose.json", "screen-labels.json")]
    paths.extend((GUIDE / "screens").glob("*.svg"))
    content = "\n".join(path.read_text(encoding="utf8") for path in paths)
    # 따옴표 안의 이름, 문장에 삽입되는 {메뉴}, SVG의 글자와 제목을 포함한다.
    names = set(re.findall(r"""['"]([^'"\n]+)['"]""", content))
    names.update(re.findall(r"\{([^{}:\n]+)(?::[^{}\n]+)?\}", content))
    names.update(re.findall(r">([^<>\n]+)<", content))
    names.update(label.split(" · ")[0] for label in tuple(names) if " · " in label)
    pack["strings"] = {key: row for key, row in pack["strings"].items() if key in names}
    return pack


def song_catalog(languages):
    """파일 목록, 다운로드 크기와 모든 언어의 설명을 한 곳에서 검증한다."""
    songs = json.loads((GUIDE / "songs.json").read_text(encoding="utf8"))
    titles, locales = songs["titles"], songs["locales"]
    if set(locales) != {code for code, _ in languages}:
        raise ValueError("Check the language list in songs.json")
    songs["sizes"] = {}
    for name, pair in titles.items():
        if not re.fullmatch(r"[a-z0-9-]+\.(?:amm|aml)", name) or len(pair) != 2 or not all(pair):
            raise ValueError(f"Invalid song title or filename: {name}")
        path = ROOT / "samples/modules" / name
        songs["sizes"][name] = path.stat().st_size
        if path.suffix == ".aml":
            # 목록만 따로 배포하면 재생할 수 없으므로 상대 경로가 모두 공개 곡을 가리키는지 확인한다.
            tracks = json.loads(path.read_text(encoding="utf8"))["paths"]
            if not tracks or any(track not in titles or not track.endswith(".amm") for track in tracks):
                raise ValueError(f"Missing playlist track: {name}")
    for code, row in locales.items():
        if set(row) != {"heading", "intro", "credits", *titles}:
            raise ValueError(f"Check the song list for {code}")
        for key, value in row.items():
            if (not value.strip() or re.search(r"[<>{}\n]", value)
                    or (code != "ko" and re.search("[가-힣]", value))
                    or (code != "en" and value == locales["en"][key])):
                raise ValueError(f"Check song translation: {code} / {key}")
    return songs


def readmes(languages, songs):
    """한·영 소개의 곡 목록과 다른 언어의 빠른 시작 문서를 같은 자료로 만든다."""
    lessons = json.loads((GUIDE / "lessons.json").read_text(encoding="utf8"))
    pages = "https://baram-infotech.github.io/Amigo_Musician/"
    credit = "[ACE Music](https://acemusic.ai) V1 Flash"
    index = [f"# Amigo Suite · {VERSION}", "", credit, ""]
    for code, native in languages:
        row = songs["locales"][code]
        primary = code in {"ko", "en"}
        name = {"ko": "README.md", "en": "README.en.md"}.get(code, f"docs/readme/{code}.md")
        base = "" if primary else "../../"
        link = f"../../{name}" if primary else f"{code}.md"
        index.append(f"- [{native}]({link}) · {row['heading']}")
        lines = [f"## {row['heading']}", "", row["intro"], ""]
        for file, pair in songs["titles"].items():
            title = pair[0 if code == "ko" else 1]
            size = songs["sizes"][file]
            display_size = f"{size} B" if size < 100_000 else f"{size / 1_000_000:.1f} MB"
            lines.append(f"- [{title}]({base}samples/modules/{file}) ({display_size}) — {row[file]}")
        lines.extend(["", f"[{row['credits']}]({base}MUSIC.md)"])
        if primary:
            original = (ROOT / name).read_text(encoding="utf8")
            before, block = original.split("<!-- songs -->")
            _, after = block.split("<!-- /songs -->")
            yield name, before + "<!-- songs -->\n" + "\n".join(lines) + "\n<!-- /songs -->" + after
        else:
            guide, tutorial, *steps = lessons[code]
            intro = [
                f"# Amigo Suite · {VERSION} · [{native}](README.md)", "",
                f"[{guide}]({pages}index.html?lang={code}) · [{tutorial}]({pages}tutorial.html?lang={code})",
                "", "## Amigo Musician", "", credit, "",
                "[![Amigo Musician](../guide/videos/Timeline-preview.webp)](../guide/videos/AmigoTimeline.mp4)",
                "", f"### {tutorial} · [First Light](../../examples/first-light.amm)", "",
                *(f"{i}. {step}" for i, step in enumerate(steps, 1)),
                "", "## Amigo Instrument", "",
                "[![Amigo Instrument](../screenshots/instrument-drums.png)](../screenshots/README.md)",
                "", "## Amigo Player", "",
                "[![Amigo Player](../guide/videos/Player-preview.webp)](../guide/videos/AmigoPlayer.mp4)", "",
            ]
            yield name, "\n".join(intro + lines) + "\n"
    yield "docs/readme/README.md", "\n".join(index) + "\n"


def sync_pages(refresh):
    terms = guide_terms()
    songs = song_catalog(terms["languages"])
    generated = {name: render_page(name, terms, songs) for name in PAGES}
    generated["terms.json"] = json.dumps(terms, ensure_ascii=False, indent=2) + "\n"
    for app, args in VIDEOS.items():
        generated[f"videos/{app}.svg"] = preview_svg(app, *args)
    outputs = {f"docs/guide/{k}": v for k, v in generated.items()}
    outputs.update(readmes(terms["languages"], songs))
    for name, html in outputs.items():
        path = ROOT / name
        if refresh:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(html, encoding="utf-8")
        elif not path.exists() or html != path.read_text(encoding="utf-8"):
            raise SystemExit(f"{name} is stale. Run python3 tools/build-guide.py --refresh")
    return songs


def build(output: Path, songs):
    contact = b64encode(address("AMIGO_SUPPORT_EMAIL").encode("ascii")).decode("ascii")
    files = {name: GUIDE / name for name in (*PAGES, "robots.txt", "instruments.html", "privacy.html")}
    for app in VIDEOS:
        file = f"videos/Amigo{app}.mp4"
        files[file] = GUIDE / file
    files.update({name: ROOT / name for name in DOWNLOADS})
    for song in songs["titles"]:
        path = f"samples/modules/{song}"
        files[path] = ROOT / path
    # 수동 배포에서도 소스 ZIP과 같은 기준을 적용한다. 실패하면 출력 전에 중단한다.
    approved = read_approvals((ROOT / LOCK).read_text(encoding="utf8"))
    for source in files.values():
        if source.suffix.lower() in MEDIA:
            name = source.relative_to(ROOT).as_posix()
            # 대형 악기·곡도 일정 크기씩 읽어 검증한다. 파일 전체를 메모리에 올리지 않는다.
            with source.open("rb") as stream:
                check_media(name, hashlib.file_digest(stream, "sha256").hexdigest(), approved)
    # 기존 폴더를 재사용할 때 이전에 넣어 둔 파일이 Pages 산출물에 섞이지 않게 한다.
    if output.is_symlink() or any(
        p.is_symlink() or (p.is_file() and p.relative_to(output).as_posix() not in files)
        for p in output.rglob("*")
    ):
        raise ValueError(f"Choose a clean output directory: {output}")
    for name, source in files.items():
        dest = output / name
        dest.parent.mkdir(parents=True, exist_ok=True)
        if source.suffix == ".html":
            html = source.read_text(encoding="utf-8")
            html = html.replace('data-contact=""', f'data-contact="{contact}"')
            for attr in ("examples", "songs", "license"):
                html = html.replace(f'data-{attr}="../../', f'data-{attr}="')
            if name == "instruments.html":
                html = html.replace('data-base="../../"', 'data-base=""')
            dest.write_text(html, encoding="utf-8")
        else:
            copyfile(source, dest)
    print(output / "index.html")


if __name__ == "__main__":
    args = ArgumentParser(description=__doc__)
    mode = args.add_mutually_exclusive_group()
    mode.add_argument("--output", type=Path, default=ROOT / "build/musician-guide")
    mode.add_argument("--refresh", action="store_true", help="Regenerate the standalone HTML in docs/guide")
    mode.add_argument("--check", action="store_true", help="Check that standalone HTML is current")
    args.add_argument("--publish", action="store_true", help="Require reviewed policy and public contact")
    mode.add_argument("--organization-robots", type=Path, metavar="FILE")
    options = args.parse_args()
    if options.organization_robots:
        # 기존 조직의 다른 사이트에 적용하지 않도록 이 프로젝트 경로에만 한정한다.
        rules = (GUIDE / "robots.txt").read_text(encoding="utf8")
        rules = rules.replace(": /", ": /Amigo_Musician/")
        with options.organization_robots.open("x", encoding="utf8") as target:
            target.write(rules)
        raise SystemExit
    if options.publish:
        if not address("AMIGO_SUPPORT_EMAIL"):
            args.error("Public support contact required")
        if 'data-policy-status="approved"' not in (GUIDE / "privacy.html").read_text(encoding="utf8"):
            args.error("Privacy policy review required before publishing")
    songs = sync_pages(options.refresh)
    if not (options.refresh or options.check):
        build(options.output, songs)
