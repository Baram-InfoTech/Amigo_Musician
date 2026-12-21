"""Turn a local instrumental ABC score and its stereo mix into an AMM with embedded instruments.

Python 3.14+, NumPy, FFmpeg, abc2midi and Cargo.
"""
import argparse
import json
import math
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZIP_ZSTANDARD, ZipFile

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
RATE = 24000
HOP = 0.005
HZ = 440 * 2 ** ((np.arange(128) - 69) / 12)
# Korean display name, family, pan, release
FOLK = {
    "wind": ("목관 선율", "Wind", .21, .10),
    "pluck": ("기타 선율", "Strings", -.32, .18),
    "arp": ("기타 분산화음", "Strings", -.49, .19),
    "bass": ("저음 현", "Strings", .02, .12),
    "tap": ("리듬 터치", "Drums", .24, .06),
}

QUARTET = {
    "piano": ("피아노 선율", "Keys", .12, .18),
    "keys": ("피아노 왼손", "Keys", -.12, .14),
    "comp": ("일렉기타 반주", "Strings", -.38, .09),
    "jazz_bass": ("재즈 베이스", "Strings", .0, .09),
    "tap": FOLK["tap"],
}
PARTS = {**FOLK, **QUARTET}


def read_mix(path):
    raw = subprocess.check_output(["ffmpeg", "-v", "error", "-xerror", "-i", path,
                                   "-ac", "1", "-ar", str(RATE), "-f", "f32le", "-"])
    x = np.frombuffer(raw, "<f4")
    if len(x) < 2*RATE or not np.isfinite(x).all() or abs(x).max() < 1e-5:
        raise ValueError("Reference must contain at least two seconds of audible music")
    return x


def spectrum(x):
    """5 ms clock, separate windows for attacks and pitched partials."""
    peaks, flux, taps = [], [], []
    hop = round(RATE * HOP)
    frames = np.lib.stride_tricks.sliding_window_view(np.pad(x, 1536), 3072)[::hop]
    bins = np.rint(HZ[:96] * 8192 / RATE).astype(int)
    previous = np.zeros(385)
    for i in range(0, len(frames), 256):
        batch = frames[i:i+256]
        spec = abs(np.fft.rfft(batch * np.hanning(3072), n=8192))
        # Peak values at the fundamental; reject the skirts of louder neighbours.
        mag = spec[:, bins]
        contrast = mag - .4 * (spec[:, bins+5] + spec[:, np.maximum(0, bins-5)])
        peaks.append(np.maximum(0, contrast))
        short = abs(np.fft.rfft(batch[:, 1152:1920] * np.hanning(768)))
        taps.extend(np.mean(short[:, 145:], axis=1))
        compressed = short ** .6
        flux.extend(np.maximum(0, np.diff(compressed, axis=0, prepend=previous[None])).sum(axis=1))
        previous = compressed[-1]
    pitch = np.vstack(peaks)
    return pitch / max(np.percentile(pitch.max(axis=1), 95), 1e-8), np.array(flux), np.array(taps)


def clock(flux, bpm, beats):
    """Track a varying pulse near the notated tempo without shifting whole phrases."""
    pulse = np.convolve(flux, np.hanning(9), mode="same")
    pulse /= max(np.percentile(pulse, 98), 1e-9)
    # Locate the strongest eighth-note grid, anchored to the first audible attack.
    first = np.flatnonzero(pulse > .29)
    if not len(first):
        raise ValueError("No beat candidates")
    start = first[0]
    offsets = np.arange(-8, 12)
    half = np.arange(0, beats, .5)
    weights = np.exp(-.002 * (offsets-2)**2)

    def match(rate):
        idx = start + np.rint(half * 60 / (rate*HOP)).astype(int)
        candidates = pulse[np.clip(idx[:, None] + offsets, 0, len(pulse)-1)]
        return (candidates * weights).max(axis=1).mean() - .1*abs(rate/bpm-1)

    tempo = max(bpm * np.linspace(.955, 1.045, 181), key=match)
    # Follow local rubato with a bounded phase change per beat.
    phase = float(start)
    step = 60 / tempo / HOP
    times = []
    delta = np.arange(-round(step*.18), round(step*.18)+1)
    for _ in range(int(np.ceil(beats))+1):
        idx = np.rint(phase + delta[:, None] + step * np.arange(4)/2).astype(int)
        score = pulse[np.clip(idx, 0, len(pulse)-1)].sum(axis=1) - .035*abs(delta)
        phase += delta[score.argmax()]
        times.append(max(0., phase * HOP))
        phase += step
    return round(float(tempo), 3), np.array(times)


def voices(score):
    """abc2midi writes block chords, a bass and the played voices on separate channels."""
    tracks = [t["notes"] for t in score["tracks"] if t["notes"]]
    poly = [n for n in tracks if len({round(v["at"], 2) for v in n}) < .75*len(n)]
    if len(poly) != 1 or len(tracks) < 3:
        raise ValueError("Expected an ABC melody with chord symbols and abc2midi accompaniment")
    mono = [n for n in tracks if n is not poly[0]]
    bass = min(mono, key=lambda notes: np.median([v["key"] for v in notes]))
    melody = sorted((v for n in mono if n is not bass for v in n), key=lambda n: n["at"])
    origin = min(n[0]["at"] for n in tracks)

    def relative(notes):
        return [(round(n["at"]-origin, 3), n["key"], n["len"]) for n in notes]

    return relative(melody), relative(bass), relative(poly[0])


def melody_clock(pitch, melody, bpm, beats):
    """Locate the first written note even when the drummer plays an earlier pickup."""
    notes = [(at, k) for at, k, _ in melody if 12 <= k < pitch.shape[1]]
    if not notes:
        raise ValueError("No lead notes within the analyzed register")
    at, keys = np.array(notes).T
    keys = keys.astype(int)
    offsets = np.arange(0., 4*60/bpm, 2*HOP)

    def response(t):
        idx = np.clip(np.rint(t/HOP).astype(int), 0, len(pitch)-1)
        return np.log1p(4*np.maximum(pitch[idx, keys], .4*pitch[idx, keys-12]))

    best = (-np.inf, bpm, 0.)
    for rate in bpm*np.linspace(.955, 1.045, 181):
        t = at*60/rate + offsets[:, None]
        onset = .55*response(t+.06) + .45*response(t+.115) - .4*response(t-.045)
        score = onset.mean(axis=1) - .1*abs(rate/bpm-1)
        i = score.argmax()
        if score[i] > best[0]:
            best = score[i], rate, offsets[i]
    _, tempo, start = best
    return round(float(tempo), 3), start + np.arange(int(np.ceil(beats))+1)*60/tempo


def bar_length(abc):
    """Flash의 고정 박자 헤더를 MIDI 기준 4분음표 단위로 읽는다."""
    meter = re.search(r"^M:[ \t]*(\d+)[ \t]*/[ \t]*(\d+)", abc, re.MULTILINE)
    if meter:
        numerator, denominator = map(int, meter.groups())
        if 1 <= numerator <= 32 and denominator in (1, 2, 4, 8, 16, 32):
            return 4 * numerator / denominator
    return 4  # 공통박자 C, 자른박자 C|, 박자 생략 시 기본값


def fit_score(parts, bpm, seconds, pitch, flux, *, quartet, bar=4):
    """Flash의 ABC와 실제 음원에 공통으로 쓸 박자 격자와 연주 구간을 구한다."""
    if not math.isfinite(bpm) or bpm <= 0:
        raise ValueError("Invalid ABC tempo")
    written = max(at + length for part in parts for at, _, length in part)
    if not math.isfinite(written) or written <= 0:
        raise ValueError("Invalid ABC duration")
    target = seconds * bpm / 60
    # Flash가 짧은 요청에도 여러 절을 모두 쓸 수 있다. 악보 전체를 압축하면
    # 템포가 급격히 빨라진다. 녹음에 들어갈 선율만으로 첫 박과 속도를 찾는다.
    lead = [note for note in parts[0] if note[0] < target]
    if not lead:
        raise ValueError("No melody within the reference duration")
    if quartet:
        tempo, grid = melody_clock(pitch, lead, bpm, target)
    else:
        tempo, grid = clock(flux, bpm, target)

    # 빠르게 연주된 경우에도 음원 끝에서 마지막 박을 보간할 수 있게 한다.
    if grid[-1] < seconds:
        step = 60 / tempo
        grid = np.r_[grid, grid[-1] + step * np.arange(1, math.ceil((seconds-grid[-1])/step)+1)]
    end = float(np.interp(seconds, grid, np.arange(len(grid))))
    # 한 마디와 전체 길이의 20% 중 더 짧은 값까지는 끝 쉼표로 둔다.
    # 각 성부를 따로 반복하면 못갖춘마디나 끝 쉼표 때문에 화성이 어긋난다.
    period = bar * math.ceil(written / bar)
    repeat = end - written > min(bar, .2 * end)
    repeats = math.ceil(end / period) if repeat else 1
    beats = min(end, (repeats-1) * period + written)
    fitted = []
    for part in parts:
        notes = []
        for i in range(repeats):
            for at, key, length in part:
                start = i * period + at
                if start >= beats:
                    break
                notes.append((start, key, min(length, beats-start)))
        if not notes:
            raise ValueError("Missing melody or accompaniment within the reference duration")
        fitted.append(notes)
    return tempo, grid, beats, fitted


def arrange(score, x, *, quartet=False, bar=4):
    lines = voices(score)
    pitch, flux, taps = spectrum(x)
    seconds = len(x)/RATE
    bpm, grid, beats, (melody, bass, chords) = fit_score(
        lines, score["bpm"], seconds, pitch, flux, quartet=quartet, bar=bar)
    ticks = np.arange(len(grid))

    def time(beat):
        return float(np.interp(beat, ticks, grid))

    parts = QUARTET if quartet else FOLK
    events = {role: [] for role in parts}
    # Role, MIDI range (upper end excluded), typical duration in seconds.
    if quartet:
        registers = [("jazz_bass", 28, 48, .39), ("keys", 48, 57, .48), ("comp", 57, 73, .23)]
    else:
        registers = [("bass", 34, 48, .56), ("arp", 48, 57, .55), ("arp", 57, 73, .55)]

    def put(role, at, key, length, level):
        length = min(length, seconds - at)
        if length > .055 and level > .025:
            events[role].append((at, int(key), length, float(level)))

    def energy(at, length=.17):
        i = round(at/HOP)
        return pitch[i:i+round(length/HOP)].mean(axis=0)

    # Follow the octave played by the soloist. A plucked phrase often doubles
    # the written lead an octave below, particularly before the winds enter.
    for beat, key, length in melody:
        at = time(beat)
        if at+.06 >= seconds:
            continue
        duration = time(beat+length) - at
        if duration < HOP:
            continue
        power = energy(at+.03, min(.19, duration*.8))
        if key >= len(power):
            raise ValueError("Lead is outside the supported register")
        if key >= 60 and power[key-12] > max(.17, power[key]*2.7):
            key -= 12
        level = max(power[key], .12*power.max())
        if quartet:
            put("piano", at, key, duration*1.14, level)
        else:
            role = "wind" if key >= 73 or (key >= 64 and duration > .40) else "pluck"
            put(role, at, key, duration * (.94 if role == "wind" else 1.50), level)

    # Reselect chord tones according to attacks in the recording. Do not
    # re-trigger a whole chord together on the off-beat as abc2midi does.
    lead = [(at, key) for part in events.values() for at, key, _, _ in part]
    # abc2midi starts its bass on the downbeat, which can be off the lead's eighth-note grid.
    pickup = bass[0][0] % 2 if quartet else 0.
    for beat in np.arange(pickup % .5, beats, .5):
        at = time(beat)
        if at+.10 >= seconds:
            break
        power = energy(at+.035)
        prev = energy(max(0, at-.12), .095)
        attack = np.maximum(0, power - .8*prev)
        downbeat = beat - (beat-pickup)%2
        root = min(bass, key=lambda n: abs(n[0] - downbeat))[1]
        when = min(chords, key=lambda n: abs(n[0] - (downbeat + 1)))[0]
        harmony = {k%12 for b,k,_ in chords if b == when} | {root%12}
        for role, low, high, length in registers:
            possible = [k for k in range(low, high) if k%12 in harmony]
            if not possible:
                continue
            key = max(possible, key=lambda k: attack[k])
            # At a chord change a passing bass note may precede the new root.
            strongest = low + int(power[low:high].argmax())
            if role in ("bass", "jazz_bass") and power[strongest] > max(.2, power[key]*1.6):
                key = strongest
            if attack[key] < .065 or power[key] < .105:
                continue
            if any(abs(t-at)<.06 and k == key for t,k in lead):
                continue
            if power[key] < .55 * power[max(0,key-1):key+2].max():
                continue
            put(role, at, key, length, power[key])
    # The high-frequency transient layer has no pitched backing.
    threshold = max(np.percentile(taps, 95), taps.max() * .15, 1e-8)
    for i in range(5, len(taps)-5):
        if taps[i] > threshold and taps[i] == taps[i-5:i+6].max():
            if not events["tap"] or i*HOP - events["tap"][-1][0] > .115:
                put("tap", max(0, i*HOP-.015), 60, .105, min(1., .32*taps[i]/threshold))
    # Let the cadence decay. Chord tones that continue ringing after the last
    # attack should not be cut short by the regular picking pattern.
    cadence = time(melody[-1][0]) - .55
    for part, notes in events.items():
        if part in ("wind", "tap"):
            continue
        for j, (at, k, length, level) in enumerate(notes):
            if at > cadence:
                sustain = min(max(.93, length), seconds - at)
                notes[j] = (at, k, sustain, level)
    if not lead:
        raise ValueError("No melody found in the reference")
    return bpm, events, pitch


def isolate(x, start, key, role):
    """Keep a short attack and its harmonic series, attenuating overlapping notes."""
    span = {"tap": .12, "piano": 1.05, "keys": .85}.get(role, .72)
    n = round(RATE*span)
    i = max(0, round((start-.018)*RATE))
    audio = np.zeros(n)
    chunk = x[i:i+n]
    audio[:len(chunk)] = chunk
    t = np.arange(n) / RATE
    fade = np.minimum(1., np.minimum(t/.009, (span-t)/(.025 if role == "tap" else .10)))
    spec = np.fft.rfft(audio * fade)
    hz = np.fft.rfftfreq(n, 1/RATE)
    if role == "tap":
        # Only the noisy attack; do not include a chord or a bass hit.
        mask = np.clip((hz - 3200)/1700, 0, 1)
        result = np.fft.irfft(spec * mask) * np.exp(-t*21)
    else:
        f0 = HZ[key]
        mask = np.zeros_like(hz)
        fundamental = np.linalg.norm(spec[abs(hz-f0) < 14])
        for h in range(1, min(30, int(10000/f0))+1):
            # Wider bands for vibrato and upper partials. Bound the bleed from
            # independent voices that land on low, shared harmonics.
            width = min(f0*.16, 8 + f0*h*.009)
            lo, hi = np.searchsorted(hz, [f0*h-3*width, f0*h+3*width])
            bell = np.exp(-.5*((hz[lo:hi]-f0*h)/width)**2)
            energy = np.linalg.norm(spec[lo:hi]*bell)
            cap = 1 if h == 1 else min(1., fundamental*.52/h**.85/(energy+1e-9))
            mask[lo:hi] = np.maximum(mask[lo:hi], bell*cap)
        result = np.fft.irfft(spec * mask)
        if role in ("pluck", "arp", "comp", "piano", "keys"):
            # Leave a little broadband pick noise, then taper repeated attacks.
            noise = np.fft.irfft(spec * np.clip((hz-1600)/1500, 0, 1))
            result += .35 * noise * np.exp(-35*t)
            decay = {"piano": 1.45, "keys": 1.9, "comp": 3.6}.get(role, 2.2)
            result *= np.exp(-decay*t)
    result *= fade
    peak = abs(result).max()
    if peak < 1e-7:
        raise ValueError(f"Silent {role} sample at {start:.3f}s")
    return result / peak


def select(events, pitch, role):
    """Prefer stable pitches which start here, not tails from the previous beat."""
    best = {}
    for at, key, length, level in events:
        i = round(at/HOP)
        v = pitch[i:i+100, key]
        if role == "tap":
            quality = level
        else:
            before = pitch[max(0, i-12), key]
            quality = v[:25].mean() + .65*v[25:].sum()/75 - .7*before
            if role == "wind":
                quality += min(.6, length) * v[20:].sum()/80
        if quality > best.get(key, (-np.inf,))[0]:
            best[key] = (quality, at)
    # Weak, short tones are safer to borrow from a nearby clean note.
    threshold = min(.24, max(v[0] for v in best.values()) * .5)
    return {k: v[1] for k, v in sorted(best.items()) if v[0] >= threshold}


def instruments(events, x, pitch):
    samples, patches, roots, pcm = [], [], [], []
    for role, notes in events.items():
        if not notes:
            continue
        name, family, _, release = PARTS[role]
        start = len(patches)
        roots.append(start)
        selected = select(notes, pitch, role)
        for key, at in selected.items():
            wave = isolate(x, at, key, role)
            size = len(wave)
            samples.append(dict(rate=RATE, channels=1, format="I16", frames=size,
                                codec="zstd", source=f"Reference · {at:.3f}s · MIDI {key}"))
            pcm.append(np.rint(wave*29500).astype("<i2").tobytes())
            patch = dict(name=f"{name} {key}", sample=len(pcm)-1, root=key, family=family,
                         attack=.002, release=release, fade_on_release=True, gain=.55,
                         auxiliary=len(patches) != start, mode="Gate", points=[0,0,size,size])
            if role == "wind":
                # Search for a phase-matched sustain loop after the attack.
                fade = int(.036*RATE)
                a = int(.085*RATE)
                candidates = np.arange(int(.21*RATE), int(.40*RATE))
                windows = np.lib.stride_tricks.sliding_window_view(wave, fade)
                cost = np.mean((windows[candidates] - windows[a])**2, axis=1)
                b = int(candidates[cost.argmin()])
                patch.update(mode="Loop", points=[0,a,b+fade,size], crossfade=fade)
            patches.append(patch)
        patches[start]["name"] = name
        keys = list(selected)
        mapping = {}
        for key in range(128):
            index = min(range(len(keys)), key=lambda j: abs(keys[j]-key))
            if index:
                mapping[str(key)] = start+index
        patches[start]["keymap"] = mapping
    return roots, patches, samples, pcm


def make_tracks(events, roots, bpm):
    tracks = []
    levels = (dict(piano=100, keys=78, comp=72, jazz_bass=96, tap=20) if "piano" in events
              else dict(wind=120, pluck=144, arp=145, bass=97, tap=12))
    for role, entries in events.items():
        if not entries:
            continue
        name, _, pan, _ = PARTS[role]
        notes = []
        for at, key, length, level in entries:
            strength = min(1., max(.003, level**1.6 * (1.9 if 48 <= key <= 58 else 1.)))
            notes.append(dict(at=at*bpm/60, len=length*bpm/60, key=key, strength=strength, patch=None))
        effects = dict(delay=True, delay_ms=158., feedback=.31, wet=.16) if role in ("wind", "pluck", "arp") else {}
        tracks.append(dict(name=name, notes=notes, patch=roots[len(tracks)], mute=False,
                           position=[pan,0.,0.], volume=levels[role], effects=effects))
    return tracks


def archive(path, manifest, pcm):
    with ZipFile(path, "x", ZIP_ZSTANDARD) as z:
        z.writestr("song.json", json.dumps(manifest, ensure_ascii=False, allow_nan=False))
        for i, wave in enumerate(pcm):
            z.writestr(f"samples/{i}.pcm", wave)


def balance(song, reference, rendered):
    """One feedback pass on the actual player output. Leave headroom for accents."""
    observed, _, _ = spectrum(rendered)
    for track in song["tracks"]:
        if track["name"] == PARTS["tap"][0]:
            continue
        for note in track["notes"]:
            pos = round(note["at"] * 60 / song["bpm"] / HOP)
            span = round(min(.38, note["len"] * 60 / song["bpm"]) / HOP)
            ix = slice(pos, pos + span)
            key = note["key"]
            target = reference[ix, key].mean()
            actual = observed[ix, key].mean()
            ratio = np.clip((target+.045)/(actual+.045), .55, 1.7)
            note["strength"] = min(1., note["strength"] * ratio**1.2)


def worker(example):
    if executable := os.environ.get("AMIGO_ACE_WORKER"):
        return [executable, "--ace-worker", example]
    return ["cargo", "run", "--quiet", "--locked", "-p", "amm-runtime", "--example", example, "--"]


def generate(abc, reference, output, title, *, quartet=False):
    if output.exists():
        raise FileExistsError(output)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        score = work/"input.abc"
        text = abc.read_text().strip().removesuffix("</abc>").rstrip()+"\n"
        score.write_text(text)
        midi = work/"input.mid"
        conversion = subprocess.run(["abc2midi", score, "-o", midi], text=True,
                                    stdout=subprocess.PIPE, stderr=subprocess.STDOUT, check=True)
        if any(line.lower().startswith("error") for line in conversion.stdout.splitlines()):
            raise ValueError(conversion.stdout)
        subprocess.run([*worker("midi_score"), work, midi], check=True, cwd=ROOT)
        # midi_score is the runtime's strict JSON interchange format.
        project = json.loads((work/"input.json").read_bytes())
        x = read_mix(reference)
        bpm, events, pitch = arrange(project, x, quartet=quartet, bar=bar_length(text))
        roots, patches, samples, pcm = instruments(events, x, pitch)
        tracks = make_tracks(events, roots, bpm)
        song = dict(version=1, patches=patches, samples=samples, title=title, bpm=bpm,
                    tracks=tracks, controls=[], details=None,
                    song_info=dict(description="ABC 악보와 스테레오 참고 음원으로 자동 편곡. 악기는 원음에서 추정한 단음 샘플입니다."))

        def render(module, audio):
            archive(module, song, pcm)
            subprocess.run([*worker("render_arrangement"), module, audio], cwd=ROOT, check=True)

        render(work/"draft.amm", work/"draft.f32")
        draft = np.fromfile(work/"draft.f32", dtype="<f4").reshape(-1, 2)
        balance(song, pitch, draft.reshape(-1, 2, 2).mean(axis=(1, 2)))
        render(work/"arranged.amm", work/"render.f32")
        subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ar", "48000", "-ac", "2",
                        "-i", work/"render.f32", "-sample_fmt", "s32", work/"arranged.flac"], check=True)
        output.mkdir(parents=True, exist_ok=False)
        for name in ["arranged.amm", "arranged.flac"]:
            shutil.copyfile(work/name, output/name)
        print(f"{bpm} BPM, {len(pcm)} samples", {r: len(n) for r,n in events.items()})


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("score", type=Path)
    parser.add_argument("reference", type=Path)
    parser.add_argument("output", type=Path, help="New directory")
    parser.add_argument("--title")
    parser.add_argument("--piano-quartet", action="store_true",
                        help="Piano melody and left hand, electric guitar, jazz bass and percussion")
    args = parser.parse_args()
    generate(args.score, args.reference, args.output, args.title or args.score.stem, quartet=args.piano_quartet)
