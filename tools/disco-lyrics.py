"""Render just the demo's two lines of text per bar. No font files go in the plugins."""
from io import BytesIO
import json
from pathlib import Path
import re
import struct
from zipfile import ZipFile

from PIL import Image, ImageDraw, ImageFont

SAMPLES = Path(__file__).resolve().parents[1] / "engines/Samples"
FONT = "/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc"
WIDTH, HEIGHT, ROWS, SLOTS = 960, 48, 78, 40


def main():
    # AMM 규격의 performance.json은 표준 JSON이다. 시각과 음절 경계는 AMM에서만 관리한다.
    with ZipFile(SAMPLES / "DiscoShark.amm") as archive:
        lrc = json.loads(archive.read("performance.json"))["song_info"]["lyrics"]
    mask = Image.new("L", (WIDTH, HEIGHT * ROWS))
    draw = ImageDraw.Draw(mask)
    fonts = [ImageFont.truetype(FONT, size, index=1) for size in (36, 34)]
    offsets = bytearray(ROWS * SLOTS * 2)
    counts = {}
    for line in lrc.splitlines():
        tag, words = line.split("]", 1)
        if not words:
            continue
        sec = int(tag[1:3]) * 60 + int(tag[4:6])
        row = sec - 8 + counts.get(sec, 0)
        counts[sec] = counts.get(sec, 0) + 1
        text = re.sub(r"<[0-9:.]+>", "", words)
        assert len(text) < SLOTS and max(map(ord, text)) <= 0xffff
        font = fonts[row % 2]
        x = (WIDTH - font.getlength(text)) / 2
        assert x > 2
        draw.text((x, row * HEIGHT + 23), text, 255, font=font, anchor="lm")
        # 글꼴에 따른 폭 차이를 보존한다. 각 칸은 행 시작부터 n자까지의 오른쪽 경계다.
        for n in range(1, len(text) + 1):
            edge = WIDTH if n == len(text) else round(x + font.getlength(text[:n]))
            struct.pack_into("<H", offsets, (row * SLOTS + n) * 2, edge)
    assert counts == dict.fromkeys([*range(8, 80, 2), 84], 2)
    image = Image.new("RGBA", mask.size, "white")
    image.putalpha(mask)
    png = BytesIO()
    image.save(png, "PNG", optimize=True)
    (SAMPLES / "DiscoLyrics.bytes").write_bytes(offsets + png.getvalue())


if __name__ == "__main__":
    main()
