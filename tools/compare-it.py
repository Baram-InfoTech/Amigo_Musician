"""Compare an editable AMM test render with libopenmpt at identical timestamps."""
import argparse
import ctypes as c
import ctypes.util
from pathlib import Path
import subprocess

import numpy as np

RATE = 48000


def reference(path, solo=None, limit=None):
    lib = c.CDLL(ctypes.util.find_library("openmpt") or "libopenmpt.so")
    create = lib.openmpt_module_create_from_memory2
    create.argtypes = [c.c_void_p, c.c_size_t] + [c.c_void_p] * 7
    create.restype = c.c_void_p
    data = path.read_bytes()
    if solo is not None:
        if data[:4] != b"IMPM" or not 0 <= solo < 64:
            raise ValueError("Expected an IT file and a channel index from 0 to 63")
        header = bytearray(data)
        for channel in range(64):
            if channel != solo:
                header[64 + channel] |= 128
        data = bytes(header)
    module = create(data, len(data), None, None, None, None, None, None, None)
    if not module:
        raise ValueError(f"libopenmpt could not open {path}")
    buffer = (c.c_float * 4096)()
    read = lib.openmpt_module_read_interleaved_float_stereo
    read.argtypes = [c.c_void_p, c.c_int32, c.c_size_t, c.POINTER(c.c_float)]
    read.restype = c.c_size_t
    lib.openmpt_module_destroy.argtypes = [c.c_void_p]
    blocks = []
    try:
        produced = 0
        while limit is None or produced < limit:
            count = 2048 if limit is None else min(2048, limit-produced)
            frames = read(module, RATE, count, buffer)
            if not frames:
                break
            produced += frames
            blocks.append(np.ctypeslib.as_array(buffer)[:frames * 2].copy())
    finally:
        lib.openmpt_module_destroy(module)
    return np.concatenate(blocks).reshape(-1, 2)


def read_wav(path):
    raw = subprocess.check_output(["ffmpeg", "-v", "error", "-i", str(path),
                                   "-ar", str(RATE), "-ac", "2", "-f", "f32le", "-"])
    return np.frombuffer(raw, dtype="<f4").reshape(-1, 2)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("converted_wav", type=Path)
    parser.add_argument("clips", type=Path)
    parser.add_argument("seconds", type=int, nargs="+")
    parser.add_argument("--stems", type=Path, help="Compare ch-NN.wav solo excerpts at the first specified second")
    parser.add_argument("--length", type=float, default=3., help="Excerpt duration in seconds")
    args = parser.parse_args()
    if args.length <= 0:
        parser.error("--length must be positive")
    if args.stems:
        start = args.seconds[0] * RATE
        errors = []
        for path in sorted(args.stems.glob("ch-*.wav")):
            channel = int(path.stem[3:]) - 1
            a = reference(args.source, channel, start+3*RATE)[start:]
            b = read_wav(path)
            if a.shape != b.shape:
                raise ValueError(f"{path}: excerpt length differs")
            rms = lambda v: np.sqrt(np.mean(v.astype(float)**2))
            if max(rms(a), rms(b)) > 1e-8:
                errors.append((rms(a-b), channel+1, rms(a), rms(b)))
        if not errors:
            raise ValueError("No audible channel excerpts found")
        print("Solo residual RMS, channel, reference RMS, AMM RMS (linear), largest error first")
        for error, channel, a, b in sorted(errors, reverse=True):
            print(f"{error:.6f} {channel:2} {a:.6f} {b:.6f}")

    original = reference(args.source, limit=int((max(args.seconds) + args.length) * RATE))
    converted = read_wav(args.converted_wav)
    print(f"Compared render buffers in seconds: reference {len(original)/RATE:.4f}, AMM {len(converted)/RATE:.4f}")
    args.clips.mkdir(parents=True, exist_ok=True)
    print("seconds  original_dBFS  AMM_dBFS  difference_dB  stereo_correlation")
    for sec in args.seconds:
        start = sec * RATE
        end = start + round(args.length * RATE)
        if start < 0 or end > min(len(original), len(converted)):
            raise ValueError(f"Incomplete requested excerpt at {sec}s")
        a, b = original[start:end], converted[start:end]
        levels = [10 * np.log10(max(np.mean(x.astype(float)**2), 1e-20)) for x in (a, b)]
        correlation = np.corrcoef(a.ravel(), b.ravel())[0, 1]
        print(f"{sec:7} {levels[0]:14.2f} {levels[1]:9.2f} {levels[1]-levels[0]:14.2f} {correlation:19.3f}")
        pair = np.concatenate([a, np.zeros((RATE//2, 2), dtype=np.float32), b])
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE),
                        "-ac", "2", "-i", "-", "-c:a", "flac", str(args.clips / f"ab-{sec:03}s.flac")],
                       input=pair.astype("<f4", copy=False).tobytes(), check=True)


if __name__ == "__main__":
    main()
