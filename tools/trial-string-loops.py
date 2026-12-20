"""Build an audition AMI from the expressive orchestra and render its unlooped string voices.

Usage: python3 tools/trial-string-loops.py BANK.ami OUTPUT_DIRECTORY RUNTIME_LIBRARY
Requires FFmpeg, Python 3.14 and NumPy. Source performances and sample bytes stay intact.
"""
import argparse
import ctypes as c
import io
import json
from pathlib import Path
import subprocess
import wave
from zipfile import ZipFile, ZIP_ZSTANDARD

import numpy as np
from violin_sustain import steady_violin


RATE = 44100


def render_note(lib, voice, sample, pcm, key=None):
    # Exercise the native sampler at the recorded pitch and release after eight seconds.
    note = dict(at=0, len=8, key=voice["root"] if key is None else key, strength=.8)
    width = {"I16": 2, "F32": 4}[sample["format"]] * sample["channels"]
    sample = dict(sample, codec="zstd", frames=len(pcm) // width)
    manifest = dict(version=1, title="Loop audition", bpm=60, details=None, controls=[], samples=[sample],
                    patches=[voice | dict(sample=0, auxiliary=False)],
                    tracks=[dict(name="Solo", patch=0, notes=[note], mute=False)])
    data = io.BytesIO()
    with ZipFile(data, "w", ZIP_ZSTANDARD, compresslevel=1) as z:
        z.writestr("song.json", json.dumps(manifest))
        z.writestr("samples/0.pcm", pcm)
    raw = data.getvalue()
    handle = lib.amm_open(raw, len(raw), RATE)
    if not handle:
        raise ValueError(f"Cannot open trial for {voice['name']}")
    audio = np.empty((RATE * 9, 2), np.float32)
    try:
        lib.amm_play(handle)
        lib.amm_render(handle, audio.ctypes.data, len(audio))
    finally:
        lib.amm_free(handle)
    if not np.isfinite(audio).all() or not audio.any():
        raise ValueError(f"Invalid render for {voice['name']}")
    return audio


def main(source, out, library):
    if source.resolve() == (out/"string-loop-trials.ami").resolve():
        raise ValueError("Choose an output separate from the source bank")
    lib = c.CDLL(str(library.resolve()))
    lib.amm_open.restype = c.c_void_p
    lib.amm_open.argtypes = [c.c_void_p, c.c_size_t, c.c_uint32]
    lib.amm_render.argtypes = [c.c_void_p, c.c_void_p, c.c_size_t]
    lib.amm_play.argtypes = lib.amm_free.argtypes = [c.c_void_p]
    out.mkdir(parents=True, exist_ok=True)
    with ZipFile(source) as bank:
        data = json.loads(bank.read("instruments.json"))
        patches = data["patches"]
        results = []
        preview = []
        harmony = {}
        for idx in data["roots"].copy():
            root = patches[idx]
            if root["family"] != "Strings" or root["name"].endswith("안정된 아르코"):
                continue
            regions, replacements = [], {}
            for technique, label in enumerate(root["techniques"]):
                targets = sorted({r["target"] for r in root["regions"] if r["technique"] == technique
                                  and r["trigger"] == "Attack" and patches[r["target"]]["mode"] != "Loop"})
                if not targets:
                    continue
                middle = np.median([patches[j]["root"] for j in targets])
                representative = min(targets, key=lambda t: abs(patches[t]["root"] - middle))
                chord_key = {"바이올린 섹션 · 자연 아르코": 67, "비올라 섹션": 60}.get(root["name"])
                chord_voice = next((r["target"] for r in root["regions"] if technique == 0
                                   and r["technique"] == 0 and chord_key is not None
                                   and r["keys"][0] <= chord_key <= r["keys"][1]
                                   and r["strength"][0] <= .8 <= r["strength"][1]), None)
                for t in targets:
                    v = patches[t]
                    sid = v["sample"]
                    meta = data["samples"][sid].copy()
                    owner = meta.pop("pcm_ref", sid)
                    dtype, fmt = {"F32": ("<f4", "f32le"), "I16": ("<i2", "s16le")}[meta["format"]]
                    pcm = subprocess.run(["ffmpeg", "-v", "error", "-i", "pipe:0", "-f", fmt, "pipe:1"],
                                         input=bank.read(f"samples/{owner}.flac"), capture_output=True, check=True).stdout
                    x = np.frombuffer(pcm, dtype).reshape(-1, meta["channels"])
                    rate = meta["rate"]
                    candidate = steady_violin(v | dict(mode="Loop", points=[0,0,len(x),len(x)]),
                                              x, rate, cycles=24 if root["name"] == "콘트라베이스" else 6)
                    if not candidate.get("crossfade"):
                        raise ValueError(f"No usable loop: {v['name']}")
                    candidate["fade_on_release"] = True
                    if t not in replacements:
                        replacements[t] = len(patches)
                        patches.append(candidate)
                    sample = {k:val for k,val in meta.items() if k not in ("frames","codec")}
                    a,b = [render_note(lib, voice, sample, pcm) for voice in (v,candidate)]
                    if t == chord_voice:
                        harmony[chord_key] = np.stack([render_note(lib, voice, sample, pcm, chord_key)
                                                       for voice in (v, candidate)])
                    def rms_db(audio):
                        return round(float(10*np.log10(max(1e-12, np.mean(audio**2)))),2)
                    results.append(dict(instrument=root["name"], technique=label, voice=v["name"],
                                        loop_ms=round(1000*(candidate["points"][2]-candidate["points"][1])/rate,2),
                                        original_tail_db=rms_db(a[6*RATE:8*RATE]), loop_tail_db=rms_db(b[6*RATE:8*RATE])))
                    if t == representative:
                        preview.extend([a, np.zeros((RATE//2,2),np.float32), b, np.zeros((RATE,2),np.float32)])
                print(root["name"], label, len(targets),flush=True)
            if replacements:
                regions = [r | dict(target=replacements.get(r["target"],r["target"])) for r in root["regions"]]
                data["roots"].append(len(patches))
                patches.append(root | dict(name=root["name"]+" · 루프 시험",regions=regions))
        with ZipFile(out/"string-loop-trials.ami","w") as z:
            for info in bank.infolist():
                raw = json.dumps(data,ensure_ascii=False,separators=(",",":")).encode() if info.filename=="instruments.json" else bank.read(info)
                z.writestr(info.filename,raw,compress_type=info.compress_type)
    (out/"measurements.json").write_text(json.dumps(results,ensure_ascii=False,indent=2))
    if set(harmony) == {60, 67}:
        natural, looped = (harmony[60] + harmony[67]) * 0.5
        preview.extend([natural, np.zeros((RATE//2,2),np.float32), looped])
    audio = np.concatenate(preview)
    with wave.open(str(out/"original-then-loop.wav"),"wb") as w:
        w.setparams((2,2,RATE,0,"NONE",""))
        w.writeframes((audio.clip(-1,1)*32767).astype("<i2").tobytes())


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ("source","out","library"):
        parser.add_argument(arg,type=Path)
    args=parser.parse_args()
    main(args.source,args.out,args.library)
