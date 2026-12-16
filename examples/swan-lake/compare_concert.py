"""Build a level-matched listening reel from two native stereo renders."""
import argparse
import json
import subprocess
from zipfile import ZipFile

import numpy as np


RATE = 44100
PHRASES = [(2, 5), (19, 22), (48, 51), (64, 67)]


def bar_seconds(song, bar):
    beat = 4 * (bar - 1)
    previous, seconds, bpm = 0, 0, song["bpm"]
    for event in sorted(song["controls"], key=lambda item: item["beat"]):
        if event["beat"] > beat:
            break
        if "Tempo" in event["action"]:
            seconds += (event["beat"] - previous) * 60 / bpm
            bpm = event["action"]["Tempo"]
            previous = event["beat"]
    return seconds + (beat - previous) * 60 / bpm


def excerpt(path, start, length):
    raw = subprocess.check_output([
        "ffmpeg", "-v", "error", "-ss", str(start), "-i", path, "-t", str(length),
        "-ar", str(RATE), "-ac", "2", "-f", "f32le", "-",
    ])
    audio = np.frombuffer(raw, dtype="<f4").reshape(-1, 2)
    if abs(len(audio) - length * RATE) > 2 or not np.isfinite(audio).all():
        raise ValueError(f"Invalid excerpt from {path} at {start}")
    return audio


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("song", "before", "after", "output"):
        parser.add_argument(name)
    args = parser.parse_args()
    with ZipFile(args.song) as archive:
        song = json.loads(archive.read("performance.json"))
    reel = []
    silence = np.zeros((RATE // 2, 2), dtype="<f4")
    for first, last in PHRASES:
        start = bar_seconds(song, first)
        length = bar_seconds(song, last + 1) - start
        pair = [excerpt(path, start, length) for path in (args.before, args.after)]
        levels = [np.sqrt(np.mean(a.astype(float) ** 2)) for a in pair]
        if min(levels) <= 0:
            raise ValueError(f"Silent phrase at bar {first}")
        for edition, audio, level in zip(("A", "B"), pair, levels):
            print(f"{first}–{last} {edition} at {sum(map(len, reel))/RATE:.2f}s,"
                  f" raw RMS {20*np.log10(level):.2f} dBFS")
            clip = audio * (min(levels) / level)
            fade = np.linspace(0, 1, RATE // 40)[:, None]
            clip[:len(fade)] *= fade
            clip[-len(fade):] *= fade[::-1]
            reel.extend((clip, silence))
    subprocess.run([
        "ffmpeg", "-v", "error", "-y", "-f", "f32le", "-ar", str(RATE),
        "-ac", "2", "-i", "-", "-c:a", "libvorbis", "-q:a", "7", args.output,
    ], input=np.concatenate(reel[:-1]).astype("<f4").tobytes(), check=True)


if __name__ == "__main__":
    main()
