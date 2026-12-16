#!/usr/bin/env python3
"""Create the bilingual static handbook and its redistributable downloads."""
from argparse import ArgumentParser
from html import escape
import hashlib
from public_source import LOCK, MEDIA, check_media, read_approvals
import re
from base64 import b64encode
from pathlib import Path
from shutil import copyfile

from release_contacts import address

ROOT = Path(__file__).resolve().parents[1]
GUIDE = ROOT / "docs/guide"
PAGES = {
    "index.html": ("guide.js", "screens.js", "workshop.js", "manual.js"),
    "tutorial.html": ("guide.js", "screens.js", "tutorial.js"),
}
# 원본 녹화는 배포하지 않는다. 아래에 명시한 웹용 MP4만 Pages로 복사한다.
VIDEOS = {
    "Player": (830, "3:39"),
}


def poster(name):
    data = (GUIDE / "videos" / f"{name}.webp").read_bytes()
    return "data:image/webp;base64," + b64encode(data).decode("ascii")


def preview_svg(name, height, duration):
    """README에서 외부 이미지 요청 없이 보이는 재생 버튼과 시간 배지를 그린다."""
    return f'''<svg xmlns="http://www.w3.org/2000/svg" width="960" height="{height}" viewBox="0 0 960 {height}">
<title>Amigo {name} · Windows · {duration}</title>
<image href="{poster(name)}" width="960" height="{height}"/>
<g transform="translate(480 {height // 2})">
  <circle r="55" fill="#081b1c" fill-opacity=".88" stroke="#92f4cf" stroke-width="3"/>
  <path d="M-13-23 24 0-13 23Z" fill="#adffdf"/>
</g>
<g transform="translate(846 {height - 65})">
  <rect width="94" height="44" rx="9" fill="#071215" fill-opacity=".94"/>
  <text x="47" y="30" text-anchor="middle" font-family="sans-serif" font-weight="bold" font-size="24" fill="white">{duration}</text>
</g>
</svg>
'''


def video_templates():
    # 미리보기만 HTML에 포함한다. 스크립트가 화면을 그리기 전에는 MP4를 열지 않는다.
    tags = []
    for name, (height, duration) in VIDEOS.items():
        src = f"videos/Amigo{name}.mp4"
        size = (GUIDE / src).stat().st_size / 1048576
        tags.append(f'<video controls playsinline preload="none" width="960" height="{height}" '
                    f'data-app="{name}" data-duration="{duration}" data-size="{size:.1f} MiB" '
                    f'poster="{poster(name)}" src="{src}"></video>')
    return "\n".join(tags)


# 전체 samples 폴더에는 용도가 다른 음원이 있다. 출처·이용 조건을 확인한 파일만 공개한다.
DOWNLOADS = (
    "examples/first-light.amm",
    "examples/linked/first-light.amm",
    "examples/linked/first-light.ami",
    "samples/modules/switchyard-at-dawn.amm",
    "samples/modules/parallax-postcard.amm",
    "samples/modules/vivaldi-four-seasons.amm",
    "LICENSE",
    "MUSIC.md",
    "examples/listen.aml",
    "engines/Samples/ArcadeBand.ami",
    "engines/Samples/DiscoShark.txt",
    "engines/Samples/HopscotchHeights.txt",
    "samples/instruments/Amigo-Tracker-Originals.ami",
)


def render_page(name):
    """체크아웃과 Pages에서 같은 화면을 쓰도록 페이지마다 글꼴과 그림을 한 번만 넣는다."""
    def read(path):
        return (GUIDE / path).read_text(encoding="utf-8").rstrip()

    styles = [read("guide.css")]
    for family in ("KeyKR", "KeyUI", "KeyMono"):
        font = (GUIDE / "fonts" / f"{family}.woff2").read_bytes()
        data = b64encode(font).decode("ascii")
        styles.append(f"@font-face{{font-family:{family};font-display:block;"
                      f"src:url(data:font/woff2;base64,{data}) format('woff2')}}")
    # 화면을 DOM에서 가져오는 스크립트는 정적 갤러리를 모두 읽은 뒤 실행한다.
    parts = {
        "styles": "<style>\n" + "\n".join(styles) + "\n</style>",
        "logo": read("mark.svg").replace("<svg ", '<svg width="34" height="34" aria-hidden="true" ', 1),
        "licenses": escape(read("fonts/NOTICE.txt")),
        "scripts": "\n".join(f"<script>\n{read(script)}\n</script>" for script in PAGES[name]),
    }

    def insert(match):
        key = match[1]
        if key == "videos":
            return video_templates()
        if key.startswith("screen:"):
            scene = key.split(":")[1]
            svg = read(f"screens/{scene}.svg")
            return svg.replace("<svg ", f'<svg data-screen="{scene}" ', 1)
        return parts[key]

    return re.sub(r"{{([a-z:]+)}}", insert, read(name + ".in")) + "\n"


def sync_pages(refresh):
    generated = {name: render_page(name) for name in PAGES}
    for app, args in VIDEOS.items():
        generated[f"videos/{app}.svg"] = preview_svg(app, *args)
    for name, html in generated.items():
        path = GUIDE / name
        if refresh:
            path.write_text(html, encoding="utf-8")
        elif not path.exists() or html != path.read_text(encoding="utf-8"):
            raise SystemExit(f"{name} is stale. Run python3 tools/build-guide.py --refresh")


def build(output: Path):
    contact = b64encode(address("AMIGO_SUPPORT_EMAIL").encode("ascii")).decode("ascii")
    files = {name: GUIDE / name for name in (*PAGES, "robots.txt", "instruments.html", "privacy.html")}
    for app in VIDEOS:
        file = f"videos/Amigo{app}.mp4"
        files[file] = GUIDE / file
    files.update({name: ROOT / name for name in DOWNLOADS})
    # 수동 배포에서도 소스 ZIP과 같은 기준을 적용한다. 실패하면 출력 전에 중단한다.
    approved = read_approvals((ROOT / LOCK).read_text(encoding="utf8"))
    for source in files.values():
        if source.suffix.lower() in MEDIA:
            name = source.relative_to(ROOT).as_posix()
            check_media(name, hashlib.sha256(source.read_bytes()).hexdigest(), approved)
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
    sync_pages(options.refresh)
    if not (options.refresh or options.check):
        build(options.output)
