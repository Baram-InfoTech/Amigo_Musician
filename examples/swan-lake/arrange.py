"""Orchestrate the first flow of Gajewski's CC0 Swan Lake Suite for the Amigo bank."""
import argparse
from bisect import bisect_right
from pathlib import Path
import sys
import xml.etree.ElementTree as ET
from zipfile import ZipFile

sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from chamber_song import write_song

# Instrument index, fader and horizontal seat for each printed part, in score order.
SEATS = [
    (4, 29, -.32), (4, 23, -.25), (5, 79, -.13), (5, 33, -.07),
    (6, 38, .12), (6, 30, .18), (7, 31, .30), (7, 26, .36),
    (8, 42, -.44), (8, 32, -.37), (8, 29, -.51), (8, 24, -.56),
    (9, 30, .22), (9, 25, .30), (10, 33, .40), (10, 27, .47),
    (10, 30, .54), (11, 36, .59), (14, 34, -.18), (12, 53, -.65),
    (0, 85, -.52), (0, 71, -.26), (1, 48, .04), (2, 46, .34), (3, 40, .57),
]
LEVEL = dict(ppp=.30, pp=.39, p=.48, mp=.55, mf=.66, f=.76, ff=.87, fff=.97)
PITCH = dict(C=0, D=2, E=4, F=5, G=7, A=9, B=11)


def read_part(part):
    events, directions, tempi, ties = [], [], {}, {}
    divisions, transpose = 1, 0
    for bar, measure in enumerate(part.findall("measure")):
        cursor = last = 0
        for item in measure:
            if item.tag == "attributes":
                divisions = int(item.findtext("divisions", str(divisions)))
                trans = item.find("transpose")
                if trans is not None:
                    transpose = int(trans.findtext("chromatic", "0")) + 12*int(trans.findtext("octave-change", "0"))
            elif item.tag in ("backup", "forward"):
                cursor += int(item.findtext("duration")) * (1 if item.tag == "forward" else -1)
            elif item.tag in ("sound", "direction"):
                at = 4*bar + (cursor + int(item.findtext("offset", "0")))/divisions
                sound = item if item.tag == "sound" else item.find("sound")
                if sound is not None and "tempo" in sound.attrib:
                    tempi[at] = float(sound.get("tempo"))
                for mark in item.findall("direction-type/*"):
                    if mark.tag == "dynamics":
                        if mark[0].tag == "sf":
                            directions.append((at, "accent", .94))
                        else:
                            directions.append((at, "level", LEVEL[mark[0].tag]))
                    elif mark.tag == "wedge":
                        directions.append((at, "wedge", mark.get("type")))
                    elif mark.tag == "words" and mark.text in ("pizz.", "arco"):
                        directions.append((at, "bow", mark.text))
            elif item.tag == "note":
                ticks = int(item.findtext("duration"))
                if item.find("chord") is None:
                    last = cursor
                    cursor += ticks
                p = item.find("pitch")
                if p is None:
                    continue
                key = (int(p.findtext("octave"))+1)*12 + PITCH[p.findtext("step")] + int(p.findtext("alter", "0")) + transpose
                tag = (item.findtext("voice"), key)
                tied = {t.get("type") for t in item.findall("tie")}
                if "stop" in tied:
                    event = ties.pop(tag)
                    event[1] += ticks/divisions
                else:
                    event = [bar*4 + last/divisions, ticks/divisions, key, int(item.findtext(".//tremolo", "0"))]
                    events.append(event)
                if "start" in tied:
                    ties[tag] = event
    assert not ties
    return events, sorted(directions, key=lambda d: d[0]), tempi


def arrange(bank, score):
    tracks, controls = [], []
    tempos = {}
    names = [p.findtext("part-name") for p in score.findall("part-list/score-part")]
    for i, (part, name, (desk, volume, x)) in enumerate(zip(score.findall("part"), names, SEATS, strict=True)):
        events, marks, speed = read_part(part)
        tempos.update(speed)
        patch_id = bank["roots"][desk]
        patch = bank["patches"][patch_id]
        track = dict(name=name, patch=patch_id, volume=volume, mute=False, position=[x, .25, 0], notes=[])
        tracks.append(track)
        levels = {0: .58}
        levels.update({at: value for at, kind, value in marks if kind == "level"})
        accents = {at: value for at, kind, value in marks if kind == "accent"}
        bows = {0: 0}

        def mix(at, parameter, value):
            controls.append(dict(beat=at, action=dict(Mix=dict(tracks=[i], parameter=parameter, percent=value))))

        swell = None
        for at, kind, value in marks:
            if kind == "bow":
                technique = (2 if desk == 2 else 1) if value == "pizz." else 0
                bows[at] = technique
                mix(at, "Technique", technique)
            if kind == "wedge" and value in ("crescendo", "diminuendo"):
                swell = (at, value)
            if kind == "wedge" and value == "stop" and swell:
                start, direction = swell
                swell = None
                initial = levels[max(t for t in levels if t <= start)]
                target = levels.get(at, min(.97, initial+.14) if direction == "crescendo" else max(.30, initial-.14))
                steps = max(1, round((at-start)*2))
                for step in range(steps+1):
                    levels[start + (at-start)*step/steps] = initial + (target-initial)*step/steps
        times = sorted(levels)
        for at in times:
            mix(at, "Expression", round(51+48*levels[at], 2))
        for at, duration, key, strokes in events:
            velocity = accents.get(at, levels[times[bisect_right(times, at)-1]])
            technique = bows[max(t for t in bows if t <= at)]
            # Extend the boundary sample for a note outside the bank's recorded range.
            regions = [r for r in patch["regions"] if r["technique"] == technique and r["trigger"] == "Attack"
                       and r["strength"][0] <= velocity <= r["strength"][1]]
            if not any(r["keys"][0] <= key <= r["keys"][1] for r in regions):
                distance = lambda r: max(0, r["keys"][0]-key, key-r["keys"][1])
                nearest = min(map(distance, regions))
                patch["regions"].extend(r | dict(keys=[key,key]) for r in regions if distance(r) == nearest)
            hits = max(1, round(duration * 2**strokes)) if strokes else 1
            for j in range(hits):
                strength = velocity if j%2 == 0 else velocity*.94
                track["notes"].append(dict(at=round(at+duration*j/hits, 6),
                    len=round(duration/hits*(.88 if strokes else .98), 6), key=key, strength=round(strength, 5)))
        track["notes"].sort(key=lambda n: (n["at"], n["key"]))
    # Give the oboe phrase room, retain the printed stringendo, and hold the last cadence.
    tempos = {at: round(bpm*.84, 3) for at, bpm in tempos.items()}
    tempos.update({272: 110, 274: 99, 276: 70})
    controls.extend(dict(beat=t, action=dict(Tempo=bpm)) for t,bpm in tempos.items())
    controls.sort(key=lambda c: c["beat"])
    return tracks, controls, "차이콥스키 · 백조의 호수 · 제2막 정경", tempos[0], dict(
        composer="Pyotr Ilyich Tchaikovsky", edition="Eugene Gajewski, CC0, IMSLP #917974, flow 1",
        source="https://imslp.org/wiki/File:PMLP59697-Swan_Lake_Suite_Op20a.zip")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    with ZipFile(Path(__file__).with_name("scene.mxl")) as z:
        root = ET.fromstring(z.read(next(n for n in z.namelist() if n.endswith(".xml") and not n.startswith("META-INF/"))))
    write_song(args.bank, args.output, lambda bank: arrange(bank, root),
               alternatives=[("바이올린 섹션 · 자연 아르코", "바이올린 섹션 · 안정된 아르코")])
