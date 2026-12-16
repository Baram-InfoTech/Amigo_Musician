"""Prairie Frontier의 Christmas & Winter MIDI 악보에 FluidR3 GM 악기를 내장한다."""
import argparse
from bisect import bisect_right
from collections import defaultdict
from hashlib import sha256
from pathlib import Path
import json
import re
from zipfile import ZipFile, ZIP_STORED, ZIP_ZSTANDARD

SOURCE = "https://www.prairiefrontier.com/pfcards1/music/holiday/"
JINGLE_TITLES = dict(jingle="피아노와 밴조", jingle2="관현악 변주",
                     jinglebells_duelingbanjos="듀얼 밴조", jinglebells_bigband="빅밴드")
# 원본 MIDI의 4분음표 좌표. 변주·간주 사이에 선율이 다시 나타나는 지점을 구분한다.
# (절 또는 후렴, 시작 박, 기본 선율 대비 박 길이)
JINGLE_FORM = {
    "jingle": [('v',12,1),('c',44,1),('v',76,1),('c',108,1)],
    "jingle2": [('v',118+59/96,4),('c',334+59/96,2),('v',398+59/96,2),
                ('c',462+59/96,2),('v',574+59/96,2)],
    "jinglebells_duelingbanjos": [('v',90,1),('c',126,1),('c',284,1),('c',352,1)],
    "jinglebells_bigband": [('v',70,2),('c',134,2),('v',198,2),('c',262,2),('c',390,2)],
}

# 한 구절 안의 영어 단어와 한국어 음절이 붙는 상대 박. 한 음을 나눠 부르는
# 부분과 후렴의 'hey!'는 별도 표식을 둔다. 쉼표와 단어 사이 공백도 보존한다.
SHORT = (0,.5,1,1.5,2)
CHORUS = (0,.5,1,2,2.5,3,4,4.5,5,5.5,6)
MARKS = (
    ((0,1,1.5,2), SHORT),
    ((0,.25,.5,1.5,2), SHORT),
    ((0,.5,1,1.5,2), SHORT),
    ((0,1,1.5,2), SHORT),
    ((0,.5,1,2), SHORT),
    ((0,1,2), SHORT),
    ((0,.5,1,1.5,2,2.5,3,3.5,4,4.5,5.5,6), tuple(i/2 for i in range(13))),
    ((0,.125,1,2,3,4,5,5.5,6), CHORUS),
    ((0,.5,1,1.5,2,2.5,3,3.5,3.75,4,5,6,7), tuple(i/2 for i in range(13))+(7,)),
    ((0,1,2,3,4,5,5.5,6), CHORUS),
    ((0,.5,1,1.5,2,2.5,3,3.5,3.75,4,5,6), tuple(i/2 for i in range(13))),
)


def biling_lyrics(score, form, lines):
    tempos = {0: score["bpm"]}
    for action in score["song_info"]["initial_controls"]:
        if "Tempo" in action:
            tempos[0] = action["Tempo"]
    for event in score["controls"]:
        if "Tempo" in event["action"]:
            tempos[event["beat"]] = event["action"]["Tempo"]
    beats = sorted(tempos)
    elapsed = [0.]
    for start, end in zip(beats, beats[1:]):
        elapsed.append(elapsed[-1] + (end - start) * 60 / tempos[start])

    def stamp(beat):
        i = bisect_right(beats, beat) - 1
        ms = round(1000 * (elapsed[i] + (beat - beats[i]) * 60 / tempos[beats[i]]))
        return f"{ms // 60000:02}:{ms // 1000 % 60:02}.{ms % 1000:03}"

    cues = {}
    for section, start, scale in form:
        offsets, first = ((0,4,8,12,16,20,24), 0) if section == 'v' else ((0,8,16,24), 7)
        for i, offset in enumerate(offsets, first):
            beat = start + offset * scale
            en, ko = lines[i]
            tokens = (re.findall(r"\S+\s*", en), re.findall(r"\S\s*", ko))
            cues[beat] = [
                "".join(f"<{stamp(beat + delay * scale)}>{word}"
                        for delay, word in zip(delays, words, strict=True))
                for delays, words in zip(MARKS[i], tokens)
            ]
        cues[start + 32 * scale] = ("",)
    # 같은 시각의 두 행은 재생기에서 한 묶음으로 보인다.
    return "\n".join(f"[{stamp(beat)}]{line}" for beat, pair in sorted(cues.items()) for line in pair)


def embed(score, bank, catalog, presets, out):
    patches, samples, mapped, sample_ids = [], [], {}, {}
    def copy_patch(old):
        if old in mapped:
            return mapped[old]
        p = catalog["patches"][old].copy()
        i = p["sample"]
        if i not in sample_ids:
            sample_ids[i] = len(samples)
            sample = catalog["samples"][i]
            samples.append(sample)
            ext = "flac" if sample["codec"] == "flac" else "pcm"
            entry = bank.getinfo(f"samples/{i}.{ext}")
            out.writestr(f"samples/{sample_ids[i]}.{ext}", bank.read(entry), entry.compress_type)
        p["sample"] = sample_ids[i]
        mapped[old] = len(patches)
        patches.append(p)
        if p.get("regions"):
            p["regions"] = [r | {"target": copy_patch(r["target"])} for r in p["regions"]]
        return mapped[old]

    # 멜로디의 프로그램 변경은 가져오기에서 음표별로 보존된다. 타악기 채널은
    # 프로그램 변경에 따라 스탠더드·브러시·오케스트라 등 드럼 키트를 바꾼다.
    kits = {0: 0}
    for event in score["details"]["events"]:
        if len(event) == 5 and event[2:4] == [9, "program"]:
            kits[event[0]] = event[4]
    ticks = sorted(kits)
    old_patches = score["patches"]
    played = defaultdict(set)
    for tr in score["tracks"]:
        for n in tr["notes"]:
            name = old_patches[n.get("patch", tr["patch"])]["name"].removeprefix("GM ")
            if name.startswith("d"):
                tick = round(n["at"] * score["details"]["ppqn"])
                kit = kits[ticks[bisect_right(ticks, tick) - 1]]
                preset = presets.get((128,kit), presets[128,0])
            else:
                preset = presets[0,int(name[1:])]
            n["patch"] = copy_patch(preset)
            played[n["patch"]].add((n["key"], n["strength"]))
        tr["patch"] = tr["notes"][0]["patch"]
        for n in tr["notes"]:
            if n["patch"] == tr["patch"]:
                del n["patch"]
    # 원래 GM 음역을 넘는 높은 리코더·튜바 등의 음도 가장 가까운 샘플로 조율한다.
    # 같은 거리의 스테레오 레이어와 강약 구간은 함께 유지한다.
    for patch, notes in played.items():
        regions = patches[patch]["regions"]
        missing = set()
        for key, strength in notes:
            neighbors = []
            best = 128
            for i, r in enumerate(regions):
                lo, hi = r["strength"]
                if not lo - 1e-7 <= strength <= hi + 1e-7:
                    continue
                left, right = r["keys"]
                distance = max(left - key, key - right, 0)
                if distance == 0:
                    neighbors = []
                    break
                if distance < best:
                    best, neighbors = distance, [i]
                elif distance == best:
                    neighbors.append(i)
            missing.update((i, key) for i in neighbors)
        regions.extend(regions[i] | {"keys": [key, key]} for i, key in sorted(missing))
    # 압축 코덱과 프레임 수를 샘플별로 명시하는 AMM 컨테이너는 4판이다.
    score.update(version=1, patches=patches, samples=samples)
    for k in bank.namelist():
        if k.startswith("credits/"):
            out.writestr(k, bank.read(k), ZIP_ZSTANDARD)


def build(folder, bank_path, lyric_path, output):
    titles = json.loads(Path(__file__).with_name("catalog.json").read_text())
    raw = [line.strip() for line in lyric_path.read_text().splitlines() if line.strip()]
    if len(raw) != 22:
        raise ValueError("1절 7쌍과 후렴 4쌍을 영어·한국어 순서로 입력하세요.")
    pairs = list(zip(raw[::2], raw[1::2]))
    output.mkdir(parents=True, exist_ok=True)
    entries = []
    with ZipFile(bank_path) as bank:
        catalog = json.loads(bank.read("instruments.json"))
        presets = {}
        for i in catalog["roots"]:
            match = re.search(r"\[(\d+):(\d+)\]$", catalog["patches"][i]["name"])
            if match:
                presets[tuple(map(int, match.groups()))] = i
        for filename, names in titles.items():
            stem = Path(filename).stem
            score = json.loads((folder / "scores" / (stem + ".json")).read_text())
            info = score["song_info"]
            if stem in JINGLE_FORM:
                title = "징글벨 · " + JINGLE_TITLES[stem]
                info.update(composer="James Lord Pierpont", lyrics=biling_lyrics(score, JINGLE_FORM[stem], pairs))
            else:
                title = " / ".join(names)
            score["title"] = title
            url = SOURCE + filename
            info["description"] += f"\nPrairie Frontier · Christmas & Winter Songs\n{url}\n개인 감상용 변환. MIDI 편곡별 재배포 조건 미확인. 내장 악기 FluidR3 GM."
            score["details"].update(source_url=url, source_sha256=sha256((folder/filename).read_bytes()).hexdigest())
            with ZipFile(output / (stem + ".amm"), "w", ZIP_STORED) as out:
                embed(score, bank, catalog, presets, out)
                out.writestr("song.json", json.dumps(score, ensure_ascii=False, separators=(",",":")), ZIP_ZSTANDARD)
            entries.append(f"- [{title} ({stem}.amm)]({stem}.amm)")
            print(stem, flush=True)
    (output / "README.md").write_text(
        "# Prairie Frontier 캐럴과 겨울 음악\n\n"
        "개인 감상용 AMM 모음. 각 파일에 필요한 악기가 들어 있다. "
        "징글벨 네 편곡은 영어와 한국어 가사를 함께 표시한다. "
        "[원본 목록](https://www.prairiefrontier.com/pfcards1/midipages/holiday.html)\n\n"
        + "\n".join(entries) + "\n"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("folder", "bank", "lyrics", "output"):
        parser.add_argument(arg, type=Path)
    args = parser.parse_args()
    build(args.folder, args.bank, args.lyrics, args.output)
