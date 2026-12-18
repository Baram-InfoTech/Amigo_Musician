"""Compose one monophonic part for an in-memory Musician score, using local Flash ABC."""
from collections import Counter
import http.client
import json
import math
from pathlib import Path
import re
import subprocess
import sys
import time

from ace_arrange import worker

NAMES = "C C# D Eb E F F# G Ab A Bb B".split()
SCALES = {
    "major": (6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88),
    "minor": (6.33, 2.68, 3.52, 5.38, 2.6, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17),
}


def harmony(notes):
    """Duration-weighted key profile and two-beat triads, respecting the bass."""
    if not notes:
        raise ValueError("조성을 추정할 음표가 없습니다.")
    origin = min(n[0] for n in notes)
    span = max(at + length for at, length, _ in notes) - origin
    windows = [Counter() for _ in range(math.ceil(span / 2))]
    profile = Counter()
    for at, length, key in notes:
        start = at - origin
        end = start + length
        profile[key % 12] += length
        for i in range(int(start // 2), math.ceil(end / 2)):
            windows[i][key] += min(end, 2*i + 2) - max(start, 2*i)
    def fit(candidate):
        root, mode = candidate
        weights = SCALES[mode]
        return sum(w * weights[(k-root) % 12] for k, w in profile.items()) / sum(weights)
    tonic, mode = max(((root, mode) for root in range(12) for mode in SCALES), key=fit)
    scale = (0, 2, 4, 5, 7, 9, 11) if mode == "major" else (0, 2, 3, 5, 7, 8, 10)
    diatonic = {(tonic+i) % 12 for i in scale}
    chords = []
    for weights in windows:
        if not weights:
            chords.append(None)
            continue
        bass = min(weights) % 12
        def quality(chord):
            covered = sum(w for k, w in weights.items() if k % 12 in chord)
            return covered / sum(weights.values()) + .24*(chord[0] == bass) + .09*len(set(chord) & diatonic)
        chords.append(max(((k, (k+t) % 12, (k+7) % 12) for k in range(12) for t in (3, 4)), key=quality))
    return origin, span, f"{NAMES[tonic]} {mode}", chords


def request(path, data=None):
    # Do not follow redirects or inherit a proxy for the user's local score.
    conn = http.client.HTTPConnection("127.0.0.1", 23765, timeout=30)
    try:
        body = None if data is None else json.dumps(data, ensure_ascii=False).encode()
        conn.request("GET" if body is None else "POST", "/api/sessions" + path, body,
                     {"Content-Type": "application/json"})
        response = conn.getresponse()
        raw = response.read(4 << 20)
        if response.status >= 300:
            raise ValueError(raw[:500].decode(errors="replace"))
        return json.loads(raw)
    finally:
        conn.close()


def compose(options, created=None):
    session = request("", options)
    sid = session["id"]
    if not re.fullmatch("[a-zA-Z0-9_-]+", sid):
        raise ValueError("잘못된 Flash 세션")
    if created is not None:
        created.append(sid)
    cursor = 0
    latest = None
    deadline = time.monotonic() + 600
    while time.monotonic() < deadline:
        page = request(f"/{sid}/events?since={cursor}")
        for event in page["events"]:
            cursor = event["seq"]
            if event["event"] == "abc" and event.get("text"):
                latest = event["text"]
            if event["event"] == "abc_final" and event.get("text"):
                return event["text"]
            if event["event"] == "error":
                raise ValueError(event["message"])
        # Flash 0.3.0 score-only sessions end with status=complete, without
        # abc_final. Drain the cursor before accepting the last cumulative ABC.
        if page["status"] in ("done", "complete", "completed") and not page["events"] and latest:
            return latest
        if page["status"] in ("done", "complete", "completed", "error", "failed", "stopped") and not page["events"]:
            raise ValueError("Flash가 선율을 반환하지 않았습니다. 프롬프트를 바꿔 보세요.")
        time.sleep(.35)
    raise TimeoutError("Flash 악보 생성 시간 초과")


def melody(abc, work):
    path = work/"part.abc"
    path.write_text(abc.strip().removesuffix("</abc>").strip()+"\n", encoding="utf-8")
    midi = work/"part.mid"
    result = subprocess.run(["abc2midi", path, "-o", midi], cwd=work, capture_output=True, timeout=30)
    if result.returncode or re.search(b"(?im)^error", result.stdout + result.stderr):
        raise ValueError((result.stdout + result.stderr).decode(errors="replace")[-500:])
    subprocess.run([*worker("midi_score"), work, midi], check=True, timeout=30)
    tracks = json.loads((work/"part.json").read_bytes())["tracks"]
    voices = [t["notes"] for t in tracks if t["notes"]]
    # Block chords and the low automatic bass are accompaniment, not the new motif.
    mono = [v for v in voices if len({round(n["at"], 2) for n in v}) >= .85*len(v)]
    if not mono:
        raise ValueError("단선율을 찾지 못했습니다. 독주 선율을 요청하세요.")
    return max(mono, key=lambda v: sum(n["key"] for n in v)/len(v) + min(len(v), 24)*.5)


def arrange(voice, analysis, register, sparse):
    origin, span, _, chords = analysis
    start = voice[0]["at"]
    cycle = max(4, 4 * round(max(n["at"] + n["len"] - start for n in voice) / 4))
    center = sorted(n["key"] for n in voice)[len(voice)//2]
    shift = 12 * round((register - center) / 12)
    result = []
    for offset in range(0, math.ceil(span), cycle):
        for n in voice:
            beat = offset + round((n["at"]-start)*4)/4
            if beat >= min(span, offset+cycle):
                break
            chord = chords[int(beat//2)]
            if not chord or (sparse and span >= 4 and beat % 4 < 2):
                continue
            at = origin + beat
            if result and at - result[-1]["at"] < (.5 if sparse else .24):
                continue
            target = n["key"] + shift
            pitches = [k for k in range(register-12, register+13) if k % 12 in chord]
            key = min(pitches, key=lambda k: abs(k-target) + (.18*abs(k-result[-1]["key"]) if result else 0))
            duration = min(n["len"], span-beat, 2-beat%2, 1.35 if sparse else 3.)
            if duration < .08:
                continue
            if result:
                prev = result[-1]
                prev["len"] = min(prev["len"], (at-prev["at"])*.9)
            strength = (.80 if beat % 2 == 0 else .65) * (.8 + .2*n["strength"])
            result.append(dict(at=at, len=duration, key=key, strength=strength, patch=None))
    if not result:
        raise ValueError("추가할 음표가 없습니다. 전체 선율을 선택하거나 시드를 변경하세요.")
    return result


def region_harmony(notes, region):
    """Clip held notes to the edit boundaries before scoring each chord."""
    if region:
        start, end = region
        excerpt = [(max(at, start), min(at+length, end)-max(at, start), key)
                   for at, length, key in notes if at < end and at+length > start]
        return harmony(excerpt)
    return harmony(notes)


def main(work):
    spec = json.loads((work/"input.json").read_bytes())
    analysis = region_harmony(spec["notes"], spec.get("range"))
    _, span, key, chords = analysis
    progression = " ".join("-" if c is None else NAMES[c[0]] + ("m" if (c[1]-c[0]) % 12 == 3 else "")
                           for c in chords[:96])
    description = (f"Instrumental, no vocals. Compose a single melodic line for {spec['instrument']}. "
                   f"{spec['prompt']}. {key}, {spec['bpm']:.1f} BPM. "
                   f"Follow these chords, two beats each: {progression}.")
    options = dict(caption=description, abc=True, music=False, bpm=round(spec["bpm"]),
                   keyscale=key, duration=min(180, max(12, round(span*60/spec["bpm"]))), seed=spec["seed"])
    created = []
    abc = compose(options, created)
    notes = arrange(melody(abc, work), analysis, spec["register"], spec["sparse"])
    (work/"result.json").write_text(json.dumps(dict(notes=notes, options=options, session=created[0]), allow_nan=False))


if __name__ == "__main__":
    main(Path(sys.argv[1]))
