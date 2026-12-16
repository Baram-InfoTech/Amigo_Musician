"""Build the no-repeat K.183 Andante from the bundled Mutopia score and Amigo chamber AMI."""
import argparse
from collections import defaultdict, deque
from pathlib import Path
import sys
sys.path.insert(0, str(Path(__file__).resolve().parents[2] / "tools"))
from chamber_song import write_song

import mido

SOURCE = "https://www.mutopiaproject.org/cgibin/piece-info.cgi?id=1381"
# Index in the chamber bank, fader, then left/right stage position.
SEATS = [(0, 62, -.57), (1, 53, .12), (2, 62, .44), (3, 45, .67),
         (4, 48, -.31), (5, 54, -.14), (6, 49, .15), (7, 54, .29),
         (8, 48, -.43), (9, 32, .33), (10, 34, .47), (11, 31, .59),
         (12, 45, -.73), (13, 40, -.35), (14, 33, -.18), (15, 27, .71),
         (16, 33, -.66), (17, 23, .55), (0, 55, -.22)]


def parts():
    score = mido.MidiFile(Path(__file__).with_name("Symphony25_2.mid"))
    for part, staff in enumerate(score.tracks[1:]):
        held = defaultdict(deque)
        tick = 0
        for event in staff:
            tick += event.time
            if event.type == "note_on" and event.velocity:
                held[event.channel, event.note].append(tick)
            elif event.type in ("note_off", "note_on"):
                start = held[event.channel, event.note].popleft()
                beat = start / score.ticks_per_beat
                # The score unfolds A A B B. Take the opening A and closing B.
                if beat < 48 or beat >= 192:
                    at = beat if beat < 48 else beat - 144
                    yield part, at, (tick - start) / score.ticks_per_beat, event.note


def arrange(bank):
    patches = bank["patches"]
    tracks = []
    for idx, volume, x in SEATS:
        patch = bank["roots"][idx]
        tracks.append(dict(name=patches[patch]["name"], patch=patch, volume=volume,
                           position=[x, .25, 0], notes=[], mute=False))
    tracks[0]["name"] += " I"
    tracks[-1]["name"] += " II"

    def play(seat, key, at, length, strength):
        root = patches[tracks[seat]["patch"]]
        # Fit octave doublings to the actual recorded range of this instrument.
        def playable(k):
            return any(r["trigger"] == "Attack" and r["technique"] == 0
                       and r["keys"][0] <= k <= r["keys"][1]
                       and r["strength"][0] <= strength <= r["strength"][1]
                       for r in root["regions"])
        keys = [k for k in range(key % 12, 128, 12) if playable(k)]
        if not keys:
            raise ValueError((root["name"], key, strength))
        tracks[seat]["notes"].append(dict(at=at, len=length, key=min(keys, key=lambda k: abs(k-key)),
                                          strength=round(strength, 4)))

    for part, at, length, key in parts():
        bar = int(at // 2)
        phrase = bar // 4
        downbeat = at == 2 * bar
        cadence = bar % 8 >= 6 or bar >= 68
        strength = .58 + (.07 if downbeat else 0) + (.07 if cadence else 0)
        # Keep each original staff audible; pass the string theme to winds on answers.
        seat = [5, 7, 8, 0, 18, 1, 2][part]
        if part == 3 and phrase % 6 in (2, 4):
            seat = 4 if phrase % 6 == 2 else 6
        play(seat, key, at, length, strength)
        if part == 6:
            if downbeat or length >= .9:
                play(3, key - 12, at, length, .53)
            if downbeat and cadence:
                play(11, key - 12, at, length, .44)
                if key % 12 in (3, 10):  # E-flat and B-flat kettle drums
                    play(14, key, at, min(.8, length), .48)
        if part == 2 and cadence and length >= .5:
            play(10, key, at, length, .47)
        if part == 0 and cadence and length >= .5:
            play(9, key, at, length, .47)
        if part == 4 and phrase % 4 == 1:
            play(13, key, at, min(length, .48), .54)
        if part == 5 and phrase % 4 == 3:
            play(12, key + 12, at, min(length, .9), .55)
        if part == 3 and downbeat and cadence:
            play(15, key + 12, at, min(length, .6), .48)
        if part == 1 and downbeat and phrase % 4 == 2:
            play(16, key + 12, at, min(length, .8), .47)
    # Quiet, separated timpani/bass-drum punctuation and two cymbal answers.
    for bar in (15, 23, 39, 55, 69):
        play(17, 36, 2 * bar, .6, .38)
    for bar in (23, 69):
        play(17, 49, 2 * bar + 1.5, .7, .33)
    for track in tracks:
        track["notes"].sort(key=lambda n: (n["at"], n["key"]))
        assert track["notes"], track["name"]
    return tracks


def build(source, output):
    def song(bank):
        details = dict(composer="W. A. Mozart", edition="Breitkopf & Härtel (1880), Stelios Samelis / Mutopia (public domain)",
                       source=SOURCE, arrangement="Amigo chamber orchestra, without repeats; added orchestration dedicated to CC0.")
        return arrange(bank), [], "Mozart · Symphony No. 25, K. 183 — II. Andante", 56, details
    write_song(source, output, song)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bank", type=Path)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    build(args.bank, args.output)
