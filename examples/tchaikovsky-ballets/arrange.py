"""두 발레의 장면별 MIDI를 실연 샘플과 함께 하나의 편집 가능한 AMM에 담는다."""
import argparse
import json
from bisect import bisect_right
from collections import Counter, defaultdict, deque
from pathlib import Path
from zipfile import ZipFile, ZIP_STORED, ZIP_ZSTANDARD

import mido


SWAN = [
    "서주와 정경", "왈츠", "정경", "파드트루아", "파드되", "파닥시옹", "잔의 춤", "피날레",
    "호숫가의 정경", "왕자와 백조들", "오데트의 이야기", "백조들의 춤", "정경",
    "무도회 서주", "군무", "손님들의 입장과 왈츠", "정경", "파드시스", "추가 파드되",
    "헝가리 춤", "러시아 춤", "스페인 춤", "나폴리 춤", "마주르카", "무도회의 피날레",
    "간주곡", "호숫가", "작은 백조들의 춤", "정경과 피날레",
]
NUT = [
    "작은 서곡", "크리스마스트리", "행진곡", "아이들의 갤럽과 부모들의 춤", "드로셀마이어의 선물",
    "할아버지의 춤", "자정", "전투와 겨울 소나무 숲", "눈송이의 왈츠",
    "과자의 나라와 왕자의 이야기", "초콜릿 · 스페인 춤", "커피 · 아라비아 춤", "차 · 중국 춤",
    "트레파크", "갈대피리의 춤", "생강 어머니", "꽃의 왈츠", "파드되 · 도입", "타란텔라",
    "사탕요정의 춤", "파드되 · 코다", "마지막 왈츠와 아포테오시스",
]
VIOLIN = "바이올린 섹션 · 자연 아르코"
VIOLA = "비올라 섹션"
CELLO = "독주 첼로 · Bigcat"
BASS = "콘트라베이스"
STRINGS = (VIOLIN, VIOLA, CELLO, BASS)
# 곡 원본의 MIDI 음량과 별개로 현·관·타악의 녹음 레벨 차이를 보정한다.
LEVEL = {VIOLIN: 77, VIOLA: 53, CELLO: 49, BASS: 47, "플루트": 52, "오보에": 72,
         "클라리넷": 54, "바순": 51, "호른": 45, "트럼펫": 39, "트롬본": 42,
         "튜바": 45, "팀파니": 42, "하프": 64, "글로켄슈필": 46}
# 사탕요정의 춤 독립판에서 맞춘 채널 음량을 전막의 같은 악기에도 적용한다.
NUTCRACKER_LEVEL = LEVEL | {
    CELLO: 48, VIOLA: 43, VIOLIN: 87, "gm:8": 42, "클라리넷": 200, "gm:69": 42,
    "바순": 41, "플루트": 42, "트럼펫": 44, "오보에": 62,
}
# 2막 정경 독립판의 오보에와 하프, 호른 합주를 기준으로 맞춘 전막 좌석 음량.
SWAN_LEVEL = LEVEL | {"플루트": 59, "오보에": 82, "바순": 35, "호른": 67, "트롬본": 34,
                      "튜바": 32, "팀파니": 28, "하프": 43}
# 독립판에서 짧은 활을 낼 때 번갈아 사용하는 활의 시작 지점과 어택 시간(초).
SWAN_SHORT_BOWS = ((.130, .015), (.320, .020), (.510, .017))
PAN = {VIOLIN: 29., VIOLA: 57., CELLO: 69., BASS: 76., "플루트": 41., "오보에": 48.,
       "클라리넷": 53., "바순": 61., "호른": 33., "트럼펫": 58., "트롬본": 68.,
       "하프": 24., "튜바": 74., "gm:8": 39., "gm:72": 38.}
PROGRAM = {8: "gm:8", 9: "글로켄슈필", 32: BASS, 46: "하프", 47: "팀파니",
           56: "트럼펫", 57: "트롬본", 58: "튜바", 60: "호른", 61: "트롬본",
           68: "오보에", 69: "gm:69", 70: "바순", 71: "클라리넷", 72: "gm:72",
           73: "플루트", 85: "gm:52"}


def voice(program, channel, name, key, coda):
    if coda:  # 피아노 리덕션의 네 성부를 음역대로 배치한다.
        return {"Grand Piano": VIOLIN, "Instrument17": "플루트",
                "Instrument18": CELLO, "Instrument19": "호른"}[name], 0
    if channel == 9:
        return "gm:drums", 0
    if "gran cassa" in name.lower():
        return "gm:drums", 0
    if program in {40, 41, 42, 43, 44, 45, 48, 49, 50}:
        lower = name.lower()
        if "contrab" in lower or "bass" in lower:
            section = BASS
        elif "cello" in lower or "violonc" in lower:
            section = CELLO
        elif "viola" in lower or "viole" == lower:
            section = VIOLA
        elif "violin" in lower or "violon" in lower:
            section = VIOLIN
        elif program in (40, 41, 42, 43):
            section = STRINGS[program - 40]
        else:
            section = {11: VIOLIN, 12: VIOLIN, 13: VIOLA, 14: CELLO, 15: BASS}.get(
                channel, CELLO if key < 51 else VIOLIN)
        return section, (2 if section == CELLO else 1) if program == 45 else 0
    return PROGRAM.get(program, f"gm:{program}"), 0


class Orchestra:
    def __init__(self, folder, archive):
        self.archive = archive
        self.patches, self.samples = [], []
        self.sample_ids, self.leaves, self.roots = {}, {}, {}
        self.banks = []
        self.sources = {}
        for filename in ("Amigo-Concert-Orchestra.ami", "FluidR3_GM.ami"):
            bank = ZipFile(folder / filename)
            self.banks.append(bank)
            data = json.loads(bank.read("instruments.json"))
            for root in data["roots"]:
                p = data["patches"][root]
                name = p["name"]
                if filename.startswith("Fluid"):
                    if name.endswith("[128:48]"):
                        name = "gm:drums"
                    elif "[0:" in name:
                        name = "gm:" + name.split("[0:")[-1].rstrip("]")
                    else:
                        continue
                self.sources[name] = bank, data, p
            for path in bank.namelist():
                if path.startswith("credits/"):
                    archive.writestr(f"credits/{filename[:-4]}/{path[8:]}", bank.read(path))

    def sample(self, bank, data, old):
        key = bank, old
        if key not in self.sample_ids:
            dest = self.sample_ids[key] = len(self.samples)
            sample = data["samples"][old]
            self.samples.append(sample)
            ext = "flac" if sample["codec"] == "flac" else "pcm"
            self.archive.writestr(f"samples/{dest}.{ext}", bank.read(f"samples/{old}.{ext}"),
                                  ZIP_STORED if ext == "flac" else ZIP_ZSTANDARD)
        return self.sample_ids[key]

    def leaf(self, bank, data, old, short, bow):
        cache_key = bank, old, short, bow
        if cache_key not in self.leaves:
            p = data["patches"][old].copy()
            p["sample"] = self.sample(bank, data, p["sample"])
            if short:
                p.update(release=.048, fade_on_release=True)
            if bow:
                sample = self.samples[p["sample"]]
                offset, attack = bow
                end = p["points"][-1]
                start = min(round(offset * sample["rate"]), end - 1)
                p.update(mode="Gate", points=[start, start, end, end], attack=attack, crossfade=0)
            self.leaves[cache_key] = len(self.patches)
            self.patches.append(p)
        return self.leaves[cache_key]

    def patch(self, spec, used, *, swan):
        name, technique, short = spec
        bank, data, patch = self.sources[name]
        regions = [r for r in patch["regions"] if r.get("technique", 0) == technique]
        # 같은 세기에서 경계 음역을 벗어나면 가장 가까운 녹음을 조율한다.
        # 라운드로빈과 스테레오 레이어는 같은 거리의 영역을 모두 유지한다.
        coverage = defaultdict(set)
        for key, velocity in used:
            strength = velocity / 127
            candidates = [i for i,r in enumerate(regions)
                          if r["strength"][0] - 1e-7 <= strength <= r["strength"][1] + 1e-7]
            if not candidates:
                raise ValueError((name, key, strength))
            def distance(i):
                lo, hi = regions[i]["keys"]
                return max(lo - key, key - hi, 0)
            best = min(map(distance, candidates))
            for i in candidates:
                if distance(i) == best:
                    coverage[i].add(key)
        mapped = []
        for i, keys in coverage.items():
            r = regions[i]
            bounds = [min(min(keys), r["keys"][0]), max(max(keys), r["keys"][1])]
            bows = SWAN_SHORT_BOWS if swan and short and name in (VIOLIN, VIOLA) else (None,)
            for index, bow in enumerate(bows):
                target = self.leaf(bank, data, r["target"], short, bow)
                region = r | dict(technique=0, keys=bounds, target=target)
                if bow:
                    position, count = r["sequence"]
                    region["sequence"] = [(position - 1) * len(bows) + index + 1, count * len(bows)]
                mapped.append(region)
        p = patch | dict(regions=mapped, switches={}, techniques=[], sample=self.sample(bank,data,patch["sample"]))
        if technique or short:
            p["name"] += " · " + ("피치카토" if technique else "짧은 활")
        self.roots[spec] = len(self.patches)
        self.patches.append(p)


def clock(tempos):
    beats = sorted(tempos)
    times = [0.]
    for a, b in zip(beats, beats[1:]):
        times.append(times[-1] + (b - a) * tempos[a] / 1e6)
    def seconds(beat):
        i = bisect_right(beats, beat) - 1
        return times[i] + (beat - beats[i]) * tempos[beats[i]] / 1e6
    return seconds


def scene(path, coda):
    midi = mido.MidiFile(path)
    tempos = {0.: 500000}
    notes = []
    automation = defaultdict(lambda: defaultdict(dict))
    for i, track in enumerate(midi.tracks):
        tick = 0
        held = defaultdict(deque)
        programs = defaultdict(int)
        values = defaultdict(lambda: {7: 100, 11: 127})
        for event in track:
            tick += event.time
            beat = tick / midi.ticks_per_beat
            if event.type == "set_tempo":
                tempos[beat] = event.tempo
            if not hasattr(event, "channel"):
                continue
            ch = event.channel
            if event.type == "program_change":
                programs[ch] = event.program
            elif event.type == "control_change" and event.control in (7, 11):
                values[ch][event.control] = event.value
                automation[i,ch]["Expression"][beat] = round(100 * values[ch][7] * values[ch][11] / 127**2, 2)
            elif event.type == "control_change" and event.control in (1, 10, 64):
                parameter = {1: "Wheel", 10: "Pan", 64: "Pedal"}[event.control]
                automation[i,ch][parameter][beat] = event.value * 100 / 127
            elif event.type == "pitchwheel":
                value = event.pitch / (8192 if event.pitch < 0 else 8191)
                automation[i,ch]["Bend"][beat] = 50 + 50 * value
            elif event.type in ("note_on", "note_off"):
                key = event.note
                active = held[ch,key]
                if event.type == "note_on" and event.velocity:
                    name, technique = voice(programs[ch], ch, track.name, key, coda)
                    play_key = 36 if "gran cassa" in track.name.lower() else key
                    active.append((beat, play_key, event.velocity, name, technique))
                elif active:
                    start, key, velocity, name, technique = active.popleft()
                    if beat > start:
                        notes.append((start, beat, key, velocity, name, technique, i, ch))
        if any(held.values()):
            raise ValueError(f"{path}: 종료되지 않은 음표")
    return notes, tempos, automation


def arrange(which, folder, banks, output):
    swan = which == "swan"
    excerpt = which == "sugar-plum"
    levels = SWAN_LEVEL if swan else NUTCRACKER_LEVEL
    names = SWAN if swan else NUT
    title = "백조의 호수 Op.20" if swan else "호두까기인형 Op.71"
    if excerpt:
        title += " · 사탕요정의 춤"
    source = ("Jean-François Lucarelli · MIDI-Miti-Mici, Kunst der Fuge" if swan else
              "Elias Bustos Maure · Classical MIDI UK. 제14d곡은 Segundo G. Yogore의 피아노판을 관현악으로 재배치.")
    tracks, track_ids, controls, sections, usage = [], {}, [], [], defaultdict(set)
    beat_offset = elapsed = 0.
    previous_controls = {}
    if excerpt:
        source = "Elias Bustos Maure · Classical MIDI UK."
    indices = [names.index("사탕요정의 춤")] if excerpt else range(len(names))
    for index in indices:
        name = names[index]
        act = bisect_right([8, 13, 25] if swan else [9], index) + 1
        notes, tempos, expression = scene(folder / f"{index+1:02}.mid", not swan and index == 20)
        seconds = clock(tempos)
        prefix = f"{act}막 · {name}"
        sections.append(dict(title=prefix, beat=beat_offset, seconds=elapsed))
        end = max(n[1] for n in notes)
        local = defaultdict(set)
        # 보표 번호는 장면마다 바뀐다. 같은 악기·채널의 보표 순번으로 전막 트랙을 연결한다.
        groups = defaultdict(set)
        for _, _, _, _, instrument, _, staff, channel in notes:
            groups[instrument,channel].add(staff)
        slot_ids = {(instrument,channel,staff): (instrument,channel,rank)
                    for (instrument,channel), staves in groups.items()
                    for rank, staff in enumerate(sorted(staves))}
        for start, stop, key, velocity, instrument, technique, staff, channel in sorted(notes):
            short = instrument in STRINGS and not technique and seconds(stop) - seconds(start) <= .17
            spec = instrument, technique, short
            usage[spec].add((key, velocity))
            # 같은 장면에서 동일 채널의 다른 보표는 독립적으로 강약을 조절할 수 있다.
            slot = slot_ids[instrument,channel,staff]
            if slot not in track_ids:
                track_ids[slot] = len(tracks)
                tracks.append(dict(name=instrument, volume=levels.get(instrument, 52),
                                   mute=False, notes=[]))
            dest = track_ids[slot]
            local[staff,channel].add(dest)
            tracks[dest]["notes"].append(dict(at=round(beat_offset+start,6), len=round(stop-start,6),
                                               key=key, strength=velocity/127, patch=spec))
        for key, ids in local.items():
            defaults = {"Expression": 100*100/127, "Pan": 50., "Wheel": 0., "Bend": 50., "Pedal": 0.}
            for parameter, default in defaults.items():
                # 무대 좌석을 초기 패닝으로 쓰고, 원본에 패닝 지시가 있으면 그 값을 따른다.
                for dest in sorted(ids):
                    initial = default
                    if parameter == "Pan":
                        instrument = tracks[dest]["name"]
                        initial = 41. if instrument == VIOLIN and key[1] == 12 else PAN.get(instrument, 50.)
                    changes = {0.: initial} | expression[key][parameter]
                    last = previous_controls.get((dest,parameter), 100. if parameter == "Expression" else default)
                    for beat, value in sorted(changes.items()):
                        if beat > end:
                            break
                        if swan and parameter == "Expression" and tracks[dest]["name"] in STRINGS:
                            # 저현 약음도 들리도록 하되 무음과 최대 강세는 원래 값에 고정한다.
                            exponent = .65 if tracks[dest]["name"] in (VIOLIN, VIOLA) else .40
                            value = round(100 * (value / 100) ** exponent, 4)
                        if value != last:
                            controls.append(dict(beat=beat_offset+beat, action={"Mix":dict(
                                tracks=[dest], parameter=parameter, percent=value)}))
                            last = value
                    previous_controls[dest,parameter] = last
        for beat, tempo in sorted(tempos.items()):
            if beat <= end:
                controls.append(dict(beat=beat_offset+beat, action={"Tempo":60e6/tempo}))
        # 원본 MIDI의 끝에 남은 빈 마디는 제외하고 장면 사이에 한 박의 숨을 둔다.
        gap = 0 if index == indices[-1] else 1
        elapsed += seconds(end) + gap * tempos[max(b for b in tempos if b <= end)]/1e6
        beat_offset += end + gap
    with ZipFile(output, "w", ZIP_ZSTANDARD, compresslevel=6) as archive:
        orch = Orchestra(banks, archive)
        for spec, used in usage.items():
            orch.patch(spec, used, swan=swan)
        counts = defaultdict(int)
        for track in tracks:
            for n in track["notes"]:
                n["patch"] = orch.roots[n["patch"]]
            track["patch"] = Counter(n["patch"] for n in track["notes"]).most_common(1)[0][0]
            for n in track["notes"]:
                if n["patch"] == track["patch"]:
                    del n["patch"]
            name = track["name"]
            if name.startswith("gm:"):
                name = orch.patches[track["patch"]]["name"].split(" [")[0]
            counts[name] += 1
            track["name"] = f"{name} {counts[name]}"
        lyrics = []
        for s in sections:
            cs = round(s["seconds"] * 100)
            lyrics.append(f"[{cs//6000:02}:{cs//100%60:02}.{cs%100:02}]{s['title']}")
        controls.sort(key=lambda c:c["beat"])
        edition = "제2막 제14c곡 · 파드되의 제2변주" if excerpt else "전막 발레"
        info = dict(composer="표트르 일리치 차이콥스키", lyrics="\n".join(lyrics),
                    description=f"{edition} · 개인 감상용. MIDI 제작 {source} 상업 배포 허가 미확인.",
                    initial_controls=[c["action"] for c in controls if c["beat"] == 0])
        manifest = dict(version=1, title=title, bpm=120, tracks=tracks, patches=orch.patches,
                        samples=orch.samples, controls=[c for c in controls if c["beat"]>0], song_info=info,
                        details=dict(movements=sections, duration_seconds=elapsed, source=source))
        archive.writestr("song.json",json.dumps(manifest,ensure_ascii=False,separators=(",",":")))
        for bank in orch.banks:
            bank.close()
    print(title, len(sections), round(elapsed,2), "seconds,", len(tracks), "tracks,",
          sum(len(t["notes"]) for t in tracks), "notes,", len(orch.samples), "samples")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("which", choices=["swan","nut","sugar-plum"])
    for arg in ("folder","banks","output"):
        parser.add_argument(arg,type=Path)
    args = parser.parse_args()
    arrange(args.which, args.folder, args.banks, args.output)
