"""Compare combinations of the two embedded ACE arrangements against their common mix."""
import argparse
from concurrent.futures import ThreadPoolExecutor
from itertools import product
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

import numpy as np

from ace_arrange import HZ, RATE, read_mix
from ami_match import ROLES, helper, loudness, manifest, render, set_levels, write_song

WINDOW = RATE // 10


def check_scores(first, second):
    names = [t["name"] for t in first["tracks"]]
    if (not names or len(set(names)) != len(names) or not set(names) <= ROLES.keys()
            or names != [t["name"] for t in second["tracks"]]
            or first["bpm"] <= 0 or abs(first["bpm"]-second["bpm"]) > 1e-6):
        raise ValueError("Expected matching tracks and tempo from ACE stages 3 and 4")
    for song in (first, second):
        if song.get("controls") or any(not t["notes"] or t.get("mute") or t.get("solo") or not t.get("volume", 100)
                                       for t in song["tracks"]):
            raise ValueError("Use unedited arrangement files")
    for a, b in zip(first["tracks"], second["tracks"]):
        for n, m in zip(a["notes"], b["notes"], strict=True):
            if (any(abs(n[k]-m[k]) > 1e-6 for k in ("at", "len"))
                    or (n["key"] != m["key"] and ROLES[a["name"]] != "tap")):
                raise ValueError("The arrangements must use the same score")
    return max(n["at"]+n["len"] for t in first["tracks"] for n in t["notes"])*60/first["bpm"]


def solos(paths, songs, work):
    def solo(job):
        stage, idx = job
        song = songs[stage]
        tracks = [dict(t, mute=i != idx) for i,t in enumerate(song["tracks"])]
        out = work/f"solo-{stage}-{idx}.amm"
        write_song(paths[stage], out, dict(song, tracks=tracks))
        audio = render(out).reshape(-1, 4).mean(axis=1)
        if not np.any(abs(audio) > 1e-6):
            raise ValueError(f"Silent channel {idx}")
        return audio

    with ThreadPoolExecutor(2) as pool:
        jobs = product((0, 1), range(len(songs[0]["tracks"])))
        waves = list(pool.map(solo, jobs))
    mid = len(waves)//2
    return list(zip(waves[:mid], waves[mid:]))


def describe(x):
    frames = x.reshape(-1, WINDOW)
    fft = np.fft.rfft(frames*np.hanning(WINDOW), axis=1)[:, :-1]
    bands = np.linalg.norm(fft.reshape(len(frames), -1, 10), axis=2)
    return bands, frames.std(axis=1)


def cosine(x, y):
    return np.sum(x*y, axis=-1) / np.maximum(1e-12, np.linalg.norm(x, axis=-1)*np.linalg.norm(y, axis=-1))


def metrics(target, actual):
    a, env_a = target
    b, env_b = actual
    # Ignore frames without reference energy in the band being measured.
    def similarity(x, y):
        audible = np.linalg.norm(x, axis=1) > 1e-6
        return float(cosine(x, y)[audible].mean()) if audible.any() else 0.
    spectrum = similarity(a, b)
    treble = similarity(a[:, 32:], b[:, 32:])
    dynamics = float(cosine(env_a-env_a.mean(), env_b-env_b.mean()))
    return dict(spectrum=spectrum, treble=treble, dynamics=dynamics,
                score=.7*spectrum+.1*treble+.2*dynamics, tone=.9*spectrum+.1*treble)


def rank(reference, pairs, end):
    size = int(min(len(reference), round(end*RATE))//WINDOW)*WINDOW
    if size < 2*WINDOW:
        raise ValueError("Insufficient overlap")
    if any(len(a) < size for pair in pairs for a in pair):
        raise ValueError("Truncated solo render")
    target = describe(reference[:size])
    rows = []
    for stages in product((3, 4), repeat=len(pairs)):
        audio = sum(pair[s-3][:size] for pair, s in zip(pairs, stages))
        rows.append(dict(stages=stages, **metrics(target, describe(audio))))
    return sorted(rows, key=lambda r: -r["score"])


def retouch(song, stages, ref, mix):
    """Correct residual fundamental level errors without changing attack times or durations."""
    for t, stage in zip(song["tracks"], stages):
        if ROLES[t["name"]] == "tap":
            continue
        gains = []
        for n in t["notes"]:
            start = round(n["at"]*60/song["bpm"]*RATE)
            length = min(round(n["len"]*60/song["bpm"]*RATE), 8000)
            if not length or start >= min(len(mix), len(ref)):
                raise ValueError("Note outside reference or render")
            k = round(HZ[n["key"]]*8192/RATE)

            def energy(x):
                frame = x[start:start+length]
                spec = np.fft.rfft(frame*np.hanning(len(frame)), n=8192)
                return np.linalg.norm(spec[max(0,k-5):k+6])/np.sqrt(len(frame))

            ratio = np.clip((energy(ref)+.12)/(energy(mix)+.12), .45, 1.85)
            # Approximate the two velocity laws used by ami_match.velocity.
            gains.append(n["strength"]**(.5 if stage == 3 else 2) * ratio**.75)
        headroom = min(200/t["volume"], max(1., np.percentile(gains, 96)))
        t["volume"] = round(t["volume"]*headroom)
        for n, gain in zip(t["notes"], gains):
            n["strength"] = min(1., (gain/headroom)**(2 if stage == 3 else .5))


def build(paths, stages, ref, pairs, work, name):
    draft, trial = work/f"{name}-draft.amm", work/f"{name}-trial.amm"
    final = work/f"{name}.amm"
    # Native helper protocol and AMM manifests require strict JSON.
    hashes = json.loads(helper(draft, action="Combine", sources=list(map(str, paths)),
                               use_second=[s == 4 for s in stages]))
    song = manifest(draft)
    song["title"] += " · 혼합 편곡" if name == "arranged" else " · 음색 우선"
    song["song_info"] = dict(description="원음과 비교하여 파트별로 내장 악기를 선택했습니다.\n" +
        "\n".join(f"{t['name']} · {s}단계" for t,s in zip(song["tracks"], stages)))
    waves = [pair[s-3] for pair,s in zip(pairs, stages)]
    size = min(map(len, waves))
    retouch(song, stages, ref, sum(a[:size] for a in waves))
    write_song(draft, trial, song)
    render(trial)
    lufs, peak = loudness(trial.with_suffix(".f32"))
    levels = np.array([t["volume"]*10**(t.get("effects", {}).get("makeup_db", 0)/20)
                       for t in song["tracks"]])
    set_levels(song, levels*10**(min(-16-lufs, -1-peak)/20))
    write_song(draft, final, song, [paths[1]] if 4 in stages else [])
    helper(final, action="Verify", hashes=hashes)
    render(final)
    pcm = final.with_suffix(".f32")
    lufs, peak = loudness(pcm)
    if peak >= 0 or not np.isfinite(lufs):
        raise ValueError("Silent or clipped master")
    subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ar", "48000", "-ac", "2",
                    "-i", pcm, "-sample_fmt", "s32", final.with_suffix(".flac")], check=True)
    print(name, stages, lufs, peak, flush=True)
    return dict(stages=stages, hashes=hashes, lufs=lufs, peak_dbTP=peak)


def check_duration(ref, end):
    """편곡이 실제 연주를 놓친 경우와 Flash가 끝에 붙인 긴 무음을 구별한다."""
    seconds = len(ref) / RATE
    if end - .1 <= seconds <= end * 1.2 + 2:
        return
    if seconds > end * 1.2 + 2:
        # 마지막 음 뒤 2초는 감쇠 구간으로 둔다. 100 ms 단위로 확인해
        # 긴 무음 중간에 짧게 다시 등장한 연주도 전체 평균에 묻히지 않게 한다.
        blocks = np.pad(ref, (0, -len(ref) % WINDOW)).reshape(-1, WINDOW)
        levels = blocks.std(axis=1)
        tail = levels[int((end + 2) * RATE / WINDOW):]
        if levels.max() > 0 and tail.max() < levels.max() * .01:  # 가장 큰 구간보다 40 dB 이상 작은 잔향
            return
    raise ValueError("Check reference duration")


def generate(first, second, reference, output, alternate=False):
    if output.exists():
        raise FileExistsError(output)
    paths = [first.resolve(), second.resolve()]
    songs = list(map(manifest, paths))
    end = check_scores(*songs)
    ref = read_mix(reference)
    check_duration(ref, end)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        pairs = solos(paths, songs, work)
        rows = rank(ref, pairs, end)
        selected = {"arranged": rows[0]["stages"]}
        if alternate:
            best = max(r["tone"] for r in rows)
            # Within one thousandth of the best timbre score, prefer matching dynamics.
            other = max((r for r in rows if r["tone"] >= best-.001), key=lambda r:r["dynamics"])
            if other["stages"] != selected["arranged"]:
                selected["tone"] = other["stages"]
        print("Selected", selected, flush=True)
        results = {k: build(paths, s, ref, pairs, work, k) for k,s in selected.items()}
        report = dict(tracks=[t["name"] for t in songs[0]["tracks"]], results=results, estimates=rows)
        output.mkdir(parents=True)
        for name in results:
            for ext in (".amm", ".flac"):
                shutil.copyfile(work/(name+ext), output/(name+ext))
        (output/"choices.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("stage3", type=Path)
    parser.add_argument("stage4", type=Path)
    parser.add_argument("reference", type=Path)
    parser.add_argument("output", type=Path, help="New output directory")
    parser.add_argument("--alternate", action="store_true", help="Also render a distinct timbre-first choice")
    args = parser.parse_args()
    generate(args.stage3, args.stage4, args.reference, args.output, args.alternate)
