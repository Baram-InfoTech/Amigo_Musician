"""Match a tools/ace_arrange.py score to local AMI banks using the original mix."""
import argparse
import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from zipfile import ZIP_ZSTANDARD, ZipFile

import numpy as np

from ace_arrange import HZ, PARTS, RATE, ROOT, read_mix, select, spectrum, worker

# Engine manifests and the Rust helper protocol require strict JSON.
ROLES = {part[0]: role for role, part in PARTS.items()}
BINS = 7200  # 300 ms at 24 kHz, same as the native audition


def candidates(name, role):
    """Use GM programs and native names only to shortlist plausible families."""
    gm = re.search(r"\[(\d+):(\d+)\]", name)
    bank, program = map(int, gm.groups()) if gm else (None, None)
    if role == "tap":
        if bank == 128:
            return [37, 42, 44, 54, 69, 70, 76, 82]
        if re.search("하이햇|클랩|스네어", name):
            return [60]
        return []
    if bank in (64, 126, 127, 128):
        return []
    if role == "wind":
        match = program in range(68, 80) or re.search("플루트|오보에|클라리넷|바순", name)
    elif role in ("piano", "keys"):
        match = program in range(6) or "피아노" in name
    elif role == "comp":
        match = program in (26, 27, 28) or "클린 기타" in name
    elif role == "jazz_bass":
        match = program in (32, 33, 34, 35)
    elif role == "bass":
        match = program in (32, 33, 34, 35, 42, 43, 45) or re.search("베이스|첼로", name)
    else:
        match = program in (15, 24, 25, 26, 27, 28, 45, 46, 105, 106, 107) or re.search("기타|하프$", name)
    return [None] if match else []


def velocity(strength):
    # SoundFont velocity attenuation is much steeper than the square-root
    # amplitude of the original single-sample instruments.
    return strength**.25


def targets(song, mix):
    pitch = spectrum(mix)[0]
    seconds = 60 / song["bpm"]
    result = {}
    for track in song["tracks"]:
        role = ROLES.get(track["name"])
        if not role or role in result or track.get("mute") or track.get("solo"):
            raise ValueError("Use the unedited output from ace_arrange.py")
        notes = [(n["at"]*seconds, n["key"], n["len"]*seconds, n["strength"]) for n in track["notes"]]
        if not notes or max(n[0] for n in notes) >= len(mix)/RATE:
            raise ValueError("Missing notes or mismatched reference duration")
        starts = select(notes, pitch, role)
        clean = [n for n in notes if starts.get(n[1]) == n[0]]
        if not clean:
            raise ValueError(f"No representative notes for {role}")
        probes = []
        for at, key, _, level in sorted(clean, key=lambda n: -n[3])[:8]:
            i = round(at*RATE)
            raw = mix[i:i+BINS]
            probes.append((key, velocity(level), features(np.pad(raw, (0, BINS-len(raw))), key, role, True)))
        result[role] = probes
    return result


def unit(x):
    return x / max(1e-10, np.linalg.norm(x))


def features(x, key, role, reference=False):
    # Measure relative partial levels at onset and sustain. For a mixed reference,
    # suppress energy between harmonics, which often comes from other parts.
    if role == "tap":
        fft = np.abs(np.fft.rfft(x[:2400] * np.hanning(2400)))[:-1]
        if reference:
            fft *= np.clip((np.arange(len(fft))-320)/150, 0, 1)
        bands = np.linalg.norm(fft.reshape(30, -1), axis=1)
        env = np.linalg.norm(np.diff(x, prepend=0).reshape(15, -1), axis=1)
        return np.r_[unit(bands**.7)*.85, unit(env)*.45]
    frames = np.lib.stride_tricks.sliding_window_view(x, 1920)[::480]
    spec = abs(np.fft.rfft(frames*np.hanning(1920), n=4096))
    f = HZ[key]
    centers = f*np.arange(1, 1+min(18, int(11000/f)))
    width = np.minimum(.32*f, 17+centers*.012)
    low, high = (np.rint(hz*4096/RATE).astype(int) for hz in (centers-width, centers+width))
    power = np.cumsum(spec**2, axis=1)
    parts = np.sqrt(power[:, high]-power[:, low])
    env = parts[:, 0]
    onset = parts[:3].mean(axis=0)
    body = parts[3:9].mean(axis=0)
    # Downweight loud harmonics shared with simultaneous notes in the mix.
    if reference:
        for v in (onset, body):
            v[1:] = np.minimum(v[1:], v[0]*1.25/np.arange(2, len(v)+1)**.6)
    return np.r_[unit(onset**.65)*.55, unit(body**.65)*.68, unit(env)*.48]


def helper(output, **job):
    return subprocess.check_output([*worker("ami_match"), output], cwd=ROOT,
                                   input=json.dumps(job).encode())


def audition(bank, refs, path, assignments=None):
    with ZipFile(bank) as z:
        data = json.loads(z.read("instruments.json"))
    names = [data["patches"][i]["name"] for i in data["roots"]]
    del data
    jobs, groups = [], []
    for role, probes in refs.items():
        for root, name in enumerate(names):
            fixed = (assignments or {}).get(role)
            if fixed and fixed != [bank.name, root, name]:
                continue
            keys = candidates(name, role)
            if fixed and not keys:
                keys = [60 if role == "tap" else None]
            for drum in keys:
                groups.append((role, root, drum, len(jobs)))
                jobs.extend((root, drum or key, strength) for key, strength, _ in probes)
    print(bank.name, len(names), "presets,", len(jobs), "probes", flush=True)
    if not jobs:
        return
    helper(path, action="Probe", bank=str(bank), notes=jobs)
    audio = np.memmap(path, "<f4", "r", shape=(len(jobs), BINS))
    for role, root, drum, start in groups:
        distances = []
        for i, (key, _, target) in enumerate(refs[role]):
            x = audio[start+i]
            if np.max(abs(x)) < 1e-5:
                break
            distances.append(np.linalg.norm(features(x, key, role)-target))
        else:
            yield role, dict(bank=bank.name, root=root, name=names[root], drum=drum,
                             distance=float(np.mean(distances)))


def write_song(source, output, song, banks=()):
    with ZipFile(source) as src, ZipFile(output, "x", ZIP_ZSTANDARD) as z:
        z.writestr("song.json", json.dumps(song, ensure_ascii=False, allow_nan=False))
        for entry in src.infolist():
            if entry.filename != "song.json":
                z.writestr(entry.filename, src.read(entry), compress_type=entry.compress_type)
        for bank in banks:
            with ZipFile(bank) as b:
                for name in b.namelist():
                    if name.startswith(("credits/", "licenses/")):
                        z.writestr(f"credits/{bank.stem}/{name}", b.read(name))


def manifest(path):
    with ZipFile(path) as z:
        return json.loads(z.read("song.json"))


def render(path):
    pcm = path.with_suffix(".f32")
    subprocess.run([*worker("render_arrangement"), path, pcm], cwd=ROOT, check=True)
    return np.fromfile(pcm, "<f4").reshape(-1, 2)


def solo_levels(path, song):
    levels = []
    for i, track in enumerate(song["tracks"]):
        solo = path.with_name(f"{path.stem}-{i}.amm")
        tracks = [dict(t, mute=j != i) for j,t in enumerate(song["tracks"])]
        write_song(path, solo, dict(song, tracks=tracks))
        level = float(render(solo).std())
        if level < 1e-7:
            raise ValueError(f"Silent channel {track['name']}")
        levels.append(level)
    return np.array(levels)


def set_levels(song, levels):
    for t, volume in zip(song["tracks"], levels):
        t["volume"] = max(1, min(200, round(volume)))
        # Unity ratio gives linear gain on unusually quiet SoundFonts.
        fx = t.setdefault("effects", {})
        if volume > 200:
            fx.update(compressor=True, ratio=1., makeup_db=min(18., 20*np.log10(volume/200)))
        else:
            fx.pop("compressor", None)
            fx.pop("makeup_db", None)


def loudness(pcm):
    result = subprocess.run(["ffmpeg", "-nostats", "-f", "f32le", "-ar", "48000", "-ac", "2",
                             "-i", pcm, "-af", "ebur128=peak=true", "-f", "null", "-"],
                            stderr=subprocess.PIPE, text=True, check=True)
    summary = result.stderr.split("Summary:")[-1]
    values = re.findall(r"(?:I|Peak):\s+(-?[0-9.]+)", summary)
    if len(values) != 2:
        raise ValueError("Cannot measure master loudness and true peak")
    return tuple(map(float, values))


def finish(source, banks, ranking, work):
    original = manifest(source)
    best = [ranking[ROLES[t["name"]]][0] for t in original["tracks"]]
    choices = [(str(banks[row["bank"]]), row["root"]) for row in best]
    draft = work/"embedded.amm"
    hashes = json.loads(helper(draft, action="Embed", source=str(source), choices=choices))
    song = manifest(draft)
    song["title"] += " · AMI"
    song["song_info"] = dict(description="원음의 배음과 어택을 비교해 기존 AMI에서 고른 악기를 내장했습니다.")
    for track, row in zip(song["tracks"], best):
        track["volume"] = 100
        for n in track["notes"]:
            n["strength"] = velocity(n["strength"])
            if row["drum"] is not None:
                n["key"] = row["drum"]
        print(track["name"], row["bank"], row["name"], flush=True)
    # Solo rewrites always stay in the temporary folder.
    previous = work/"previous.amm"
    shutil.copyfile(source, previous)
    levels = 100 * solo_levels(previous, original) / solo_levels(draft, song)
    print("Channel levels", levels, flush=True)
    set_levels(song, levels)
    write_song(draft, work/"mix.amm", song)
    render(work/"mix.amm")
    lufs, peak = loudness(work/"mix.f32")
    print("Draft LUFS / dBTP", lufs, peak, flush=True)
    set_levels(song, levels * 10**(min(-16-lufs, -1-peak)/20))
    final = work/"arranged.amm"
    write_song(draft, final, song, sorted({banks[r["bank"]] for r in best}))
    helper(final, action="Verify", hashes=hashes)
    render(final)
    lufs, peak = loudness(work/"arranged.f32")
    print("Final LUFS / dBTP", lufs, peak)
    if not np.isfinite(lufs) or peak >= 0:
        raise ValueError("Silent or clipped master")
    subprocess.run(["ffmpeg", "-v", "error", "-f", "f32le", "-ar", "48000", "-ac", "2",
                    "-i", work/"arranged.f32", "-sample_fmt", "s32", work/"arranged.flac"], check=True)
    report = {t["name"]: dict(hash=h, candidates=len(ranking[ROLES[t["name"]]]),
              top=ranking[ROLES[t["name"]]][:5]) for t,h in zip(song["tracks"], hashes)}
    (work/"matches.json").write_text(json.dumps(report, ensure_ascii=False, indent=2)+"\n")


def generate(source, reference, output, paths, assignments=None):
    if output.exists():
        raise FileExistsError(output)
    banks = {p.name: p.resolve() for p in paths}
    if len(banks) != len(paths):
        raise ValueError("Use distinct AMI filenames")
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        refs = targets(manifest(source), read_mix(reference))
        if assignments and assignments.keys() - refs.keys():
            raise ValueError("Instrument assignment does not match arrangement")
        ranking = {role: [] for role in refs}
        for i, bank in enumerate(banks.values()):
            for role, row in audition(bank, refs, work/f"probe-{i}.f32", assignments):
                ranking[role].append(row)
        for role, rows in ranking.items():
            if not rows:
                raise ValueError(f"No audible AMI candidate for {role}")
            rows.sort(key=lambda r: r["distance"])
        finish(source.resolve(), banks, ranking, work)
        output.mkdir(parents=True)
        for name in ("arranged.amm", "arranged.flac", "matches.json"):
            shutil.copyfile(work/name, output/name)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path, help="Embedded AMM from ace_arrange.py")
    parser.add_argument("reference", type=Path)
    parser.add_argument("output", type=Path, help="New directory")
    parser.add_argument("banks", nargs="+", type=Path)
    parser.add_argument("--assignments", type=Path, help="Desktop role to [filename, root index, name] JSON")
    args = parser.parse_args()
    generate(args.source, args.reference, args.output, args.banks,
             json.loads(args.assignments.read_bytes()) if args.assignments else None)
