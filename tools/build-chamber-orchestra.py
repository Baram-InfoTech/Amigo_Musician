"""Build the Amigo Chamber Orchestra AMI from three upstream ZIPs (Python 3.14+, NumPy, FFmpeg).

Usage: python3 tools/build-chamber-orchestra.py DOWNLOAD_DIRECTORY OUTPUT.ami
"""
import argparse
import json
import posixpath
import re
import subprocess
import struct
import tempfile
from contextlib import ExitStack
from pathlib import Path
from zipfile import ZIP_STORED, ZIP_ZSTANDARD, ZipFile

import numpy as np

from violin_sustain import add_natural_section, steady_violin


ARCHIVES = {
    "Bigcat": "Karoryfer_Bigcat_cello.v1.001.zip",
    "VSCO": "VSCO-2-CE-1.1.0.zip",
    "VCSL": "VCSL-1.2.2-RC.zip",
}

# Each row is a playable root. Multiple SFZ maps supply switchable techniques.
PROGRAMS = [
    ("바이올린 섹션", "Strings", "VSCO", [("안정된 아르코", "ViolinEnsSusVib"), ("피치카토", "ViolinEnsPizz")]),
    ("비올라 섹션", "Strings", "VSCO", [("비브라토", "ViolaEnsSusVib"), ("피치카토", "ViolaEnsPizz")]),
    ("독주 첼로 · Bigcat", "Strings", "Bigcat", [("아르코", "vc_arco_sus_map"), ("스타카토", "vc_arco_staccato_map"), ("피치카토", "vc_pizz_basic")]),
    ("콘트라베이스", "Strings", "VSCO", [("비브라토", "ContrabassSusVB"), ("피치카토", "ContrabassPizz")]),
    ("플루트", "Wind", "VSCO", [("비브라토", "FluteSusVib")]),
    ("오보에", "Wind", "VSCO", [("서스테인", "OboeSusNV")]),
    ("클라리넷", "Wind", "VSCO", [("서스테인", "ClarinetSus")]),
    ("바순", "Wind", "VSCO", [("서스테인", "BassoonSus")]),
    ("호른", "Wind", "VSCO", [("서스테인", "FHornSus")]),
    ("트럼펫", "Wind", "VSCO", [("서스테인", "TrumpetSus")]),
    ("트롬본", "Wind", "VSCO", [("서스테인", "TromboneSus")]),
    ("튜바", "Wind", "VSCO", [("서스테인", "TubaSus")]),
    ("하프", "Strings", "VSCO", [("발현", "Harp")]),
    ("잉글리시 하프시코드", "Keys", "VCSL", [("기본", "Harpsichord, English - Normal")]),
    ("팀파니", "Drums", "VSCO", [("타격", "Timpani")]),
    ("글로켄슈필", "Keys", "VSCO", [("타격", "Glockenspiel")]),
    ("비브라폰", "Keys", "VCSL", [("소프트 말렛", "Vibraphone - Soft Mallets")]),
    ("관현악 타악기 키트", "Drums", "VCSL", [("타격", n) for n in ("Bass Drum 1", "Snare Drum, Modern 1", "Clash Cymbals 1")]),
]
# Additional articulation follows the natural attack already in each recording.
# cutoff (Hz), held-note sustain, decay (s), maximum wheel vibrato (cents).
TONE_PROFILES = [
    (11800, .95, .75, 0), (10600, .94, .72, 12), (9800, .96, .80, 19),
    (8500, .94, .68, 10), (13600, .96, .56, 14), (10400, .94, .52, 18),
    (11300, .97, .52, 16), (8800, .94, .56, 15), (8200, .93, .64, 11),
    (11600, .92, .49, 13), (9400, .93, .56, 10), (7200, .93, .64, 8),
    (14800, .85, 1.50, 0), (15200, .82, .78, 0), (8900, .91, .95, 0),
    (16800, .88, 1.25, 0), (14300, .93, 1.65, 0), (16200, .95, .70, 0),
]


def orchestra_tone(index):
    cutoff, sustain, decay, vibrato = TONE_PROFILES[index]
    return dict(hold=.025, decay=decay, sustain=sustain, cutoff_hz=cutoff, q=.72,
                sweep_octaves=.28 if index >= 12 else .12, sweep_seconds=.17,
                brightness_octaves=1.4, vibrato_hz=4.7 + index % 4 * .23, vibrato_cents=vibrato)


# All four standard Amigo Instrument drum pads have a voice.
KIT_KEYS = {
    "Bass Drum 1": {60: 36},
    "Snare Drum, Modern 1": {60: 40, 61: 38, 62: 41, 63: 45, 64: 37, 65: 39},
    "Clash Cymbals 1": {60: 49, 61: 42, 62: 57},
}


def read_regions(text):
    """Read only the header inheritance and opcodes used in the selected maps."""
    text = re.sub(r"//[^\n]*", "", text)
    sections = re.split(r"<(\w+)>", text)
    global_ops, group, base = {}, {}, ""
    for header, body in zip(sections[1::2], sections[2::2]):
        ops = {key: value.strip() for key, value in re.findall(
            r"(\w+)\s*=\s*(.*?)(?=\s+\w+\s*=|\Z)", body, flags=re.S)}
        if header == "control":
            base = ops.get("default_path", "")
        elif header == "global":
            global_ops, group = ops, {}
        elif header == "group":
            group = ops
        elif header == "region":
            yield base, global_ops | group | ops
        else:
            raise ValueError(f"Unexpected SFZ section: {header}")


def decode_wave(data):
    if data[:4] != b"RIFF" or data[8:12] != b"WAVE":
        raise ValueError("Expected a RIFF WAVE sample")
    chunks = {}
    offset = 12
    while offset + 8 <= len(data):
        name, size = struct.unpack_from("<4sI", data, offset)
        offset += 8
        if offset + size > len(data):
            raise ValueError("Truncated WAV chunk")
        chunks[name] = memoryview(data)[offset:offset + size]
        offset += size + (size % 2)
    codec, channels, rate, _, align, bits = struct.unpack_from("<HHIIHH", chunks[b"fmt "])
    pcm = chunks[b"data"]
    if codec != 1 or bits not in (16, 24) or align != channels * bits // 8 or len(pcm) % align:
        raise ValueError("Unexpected WAV encoding")
    frames = len(pcm) // align
    if bits == 16:
        peak = np.abs(np.frombuffer(pcm, "<i2").astype(np.int32)).max() / 32768
        fmt = "I16"
    else:
        octets = np.frombuffer(pcm, np.uint8).reshape(-1, 3).astype(np.int32)
        signed = (octets[:, 0] | octets[:, 1] << 8 | octets[:, 2] << 16) << 8 >> 8
        values = signed.astype("<f4") / np.float32(8388608)
        pcm, peak, fmt = values.tobytes(), np.abs(values).max(), "F32"
    loop = None
    smpl = chunks.get(b"smpl")
    if smpl is not None and struct.unpack_from("<I", smpl, 28)[0]:
        _, kind, start, end, _, plays = struct.unpack_from("<6I", smpl, 36)
        if kind != 0 or plays not in (0, 1) or not 0 <= start < end < frames:
            raise ValueError("Unsupported embedded sample loop")
        if plays == 0:  # Infinite sustain; a one-pass marker needs no repetition.
            loop = start, end + 1
    if peak == 0:
        raise ValueError("Silent recording")
    return bytes(pcm), dict(rate=rate, channels=channels, format=fmt), frames, float(peak), loop


def encode_recording(pcm, meta):
    # All three source libraries use integer WAV. decode_wave represents 24-bit
    # integers exactly as F32 for the AMI logical format.
    fmt = "s16le"
    if meta["format"] == "F32":
        values = np.frombuffer(pcm, "<f4")
        integers = (values * 8388608).astype("<i4")
        restored = integers.astype("<f4") / np.float32(8388608)
        if restored.tobytes() != pcm:
            raise ValueError("Source WAV did not round-trip at its native precision")
        pcm = integers.view(np.uint8).reshape(-1, 4)[:, :3].tobytes()
        fmt = "s24le"
    return subprocess.run(["ffmpeg", "-v", "error", "-f", fmt, "-ar", str(meta["rate"]),
                           "-ac", str(meta["channels"]), "-i", "pipe:0", "-c:a", "flac",
                           "-compression_level", "12", "-f", "flac", "pipe:1"],
                          input=pcm, stdout=subprocess.PIPE, check=True).stdout


def strength(low, high):
    # Adjacent MIDI layers must remain disjoint for float32 analog inputs.
    start = np.float32(max(0, (low - 0.5) / 127))
    end = np.float32((high + 0.5) / 127)
    return [float(start), 1.0 if high == 127 else float(np.nextafter(end, np.float32(0)))]


def region_spec(ops, program):
    low, high = int(ops["lokey"]), int(ops["hikey"])
    root = int(ops.get("pitch_keycenter", 60))  # SFZ defaults to middle C.
    if program in KIT_KEYS:
        if low != high:
            raise ValueError("Expected an unpitched percussion key")
        mapped = KIT_KEYS[program][low]
        root += mapped - low
        low = high = mapped
    position, length = int(ops.get("seq_position", 1)), int(ops.get("seq_length", 1))
    # The seven upper pizzicato body knocks have only one take in the source.
    if program == "vc_pizz_basic" and 77 <= low <= 83:
        length = 1
    if "lorand" in ops:
        position = {(0., .5): 1, (.5, 1.): 2}[float(ops["lorand"]), float(ops["hirand"])]
        length = 2
    return root, dict(keys=[low, high], sequence=[position, length],
                      strength=strength(int(ops.get("lovel", 0)), int(ops.get("hivel", 127))),
                      trigger=ops.get("trigger", "attack").capitalize(),
                      gain=10 ** (float(ops.get("volume", 0)) / 20))


def build(downloads, out):
    patches, roots, samples, cached = [], [], [], {}
    violin_audio = {}
    total = 0
    with ExitStack() as stack:
        sources = {k: stack.enter_context(ZipFile(downloads / v)) for k, v in ARCHIVES.items()}
        indexes = {k: {s.casefold(): s for s in z.namelist()} for k, z in sources.items()}
        for title, family, source, maps in PROGRAMS:
            z, index = sources[source], indexes[source]
            regions, levels = [], []
            labels = list(dict.fromkeys(label for label, _ in maps))
            for label, program in maps:
                sfz, = [s for s in index.values() if s.endswith("/" + program + ".sfz")]
                for base, ops in read_regions(z.read(sfz).decode("utf-8-sig")):
                    path = posixpath.normpath(posixpath.join(posixpath.dirname(sfz),
                        base.replace("\\", "/"), ops["sample"].replace("\\", "/")))
                    path = index[path.casefold()]
                    if (source, path) not in cached:
                        pcm, meta, frames, peak, loop = decode_wave(z.read(path))
                        sample = len(samples)
                        if program == "ViolinEnsSusVib":
                            dtype = "<f4" if meta["format"] == "F32" else "<i2"
                            violin_audio[sample] = np.frombuffer(pcm, dtype).reshape(-1, meta["channels"])[:meta["rate"]].copy()
                        total += len(pcm)
                        out.writestr(f"samples/{sample}.flac", encode_recording(pcm, meta), ZIP_STORED)
                        meta["frames"] = frames
                        meta["codec"] = "flac"
                        samples.append(meta | {"source": path})
                        cached[source, path] = sample, frames, peak, loop
                    sample, frames, peak, loop = cached[source, path]
                    key, region = region_spec(ops, program)
                    start = int(ops.get("offset", 0))
                    mode = "OneShot" if program in KIT_KEYS or program in ("Glockenspiel", "Timpani", "vc_arco_staccato_map") else "Gate"
                    points = [start, start, frames, frames]
                    if loop and mode == "Gate":
                        mode = "Loop"
                        points = [start, *loop, frames]
                    if not 0 <= start < frames or points != sorted(points):
                        raise ValueError(f"Invalid sample boundaries: {path}")
                    regions.append(region | dict(target=len(patches), technique=labels.index(label)))
                    levels.append(peak * region["gain"])
                    voice = dict(name=Path(path).stem, family=family, sample=sample, root=key,
                                        gain=1, auxiliary=True, mode=mode, points=points,
                                        attack=float(ops.get("ampeg_attack", .001)),
                                        release=float(ops.get("ampeg_release", .15)),
                                        fade_on_release=mode != "OneShot")
                    if program == "ViolinEnsSusVib":
                        voice = steady_violin(voice | {"mode": "Loop"}, violin_audio[sample], samples[sample]["rate"])
                    patches.append(voice)
            # Leave 2 dB of single-voice headroom, preserving relative layers and takes.
            trim = min(1., 10 ** (-2 / 20) / max(levels))
            for region in regions:
                region["gain"] *= trim
            first = min((r for r in regions if r["technique"] == 0 and r["trigger"] == "Attack"),
                        key=lambda r: abs(patches[r["target"]]["root"] - 60))
            patch = patches[first["target"]].copy()
            patch.pop("fade_on_release")  # Let each voice retain its own envelope.
            roots.append(len(patches))
            patches.append(patch | dict(name=title, auxiliary=False, techniques=labels, regions=regions, tone=orchestra_tone(len(roots)-1),
                                        switches={12+i:i for i in range(len(labels))} if len(labels)>1 else {}))
        for source, names in {"Bigcat": ["LICENSE", "readme.txt"], "VSCO": ["LICENSE", "README.md"],
                              "VCSL": ["README.md"]}.items():
            for name in names:
                path, = [p for p in sources[source].namelist() if p.count("/") == 1 and p.endswith("/"+name)]
                out.writestr(f"credits/{source}/{name}", sources[source].read(path))
    roots.append(add_natural_section(patches, roots[0], [s["frames"] for s in samples]))
    out.writestr("instruments.json", json.dumps(dict(version=1, roots=roots, patches=patches,
                  samples=samples), ensure_ascii=False, separators=(",", ":")).encode())
    print(f"{len(roots)} instruments, {len(samples)} recordings, {total:,} PCM bytes")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("downloads", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--replace", action="store_true", help="Replace an existing bank after a successful build")
    args = parser.parse_args()
    args.output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=args.output.parent) as directory:
        temporary = Path(directory) / args.output.name
        with ZipFile(temporary, "w", ZIP_ZSTANDARD, compresslevel=7) as out:
            build(args.downloads, out)
        if args.replace:
            temporary.replace(args.output)
        else:
            args.output.hardlink_to(temporary)


if __name__ == "__main__":
    main()
