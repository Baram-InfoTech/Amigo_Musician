"""Synthetic inputs only. No model, GPU, or private recordings needed."""
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
import wave
from zipfile import ZipFile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_arrange as arrange


class ArrangementTests(unittest.TestCase):
    def test_pulse(self):
        # Notated at 96, actually played at 100 BPM, with a 200 ms lead-in.
        flux = np.zeros(4000)
        flux[40::60] = 1.
        bpm, grid = arrange.clock(flux, 96, 32)
        self.assertAlmostEqual(bpm, 100, delta=.4)
        self.assertLess(np.max(abs(grid - (.2 + np.arange(33)*.6))), .025)

    def test_pickup_before_piano(self):
        pitch = np.zeros((1800, 96))
        melody = [(i, 60+i, .3) for i in range(16)]
        for at, key, _ in melody:
            onset = round((.25+at*.5)/arrange.HOP)
            pitch[onset:onset+36, key] = 1.
        bpm, grid = arrange.melody_clock(pitch, melody, 120, 16)
        self.assertAlmostEqual(bpm, 120., delta=.1)
        self.assertAlmostEqual(grid[0], .25, delta=.07)
        self.assertAlmostEqual(grid[-1], 8.25, delta=.07)

    def test_flash_excess_bars_do_not_set_tempo_or_cadence(self):
        # 실제 재현 조건과 같은 120 BPM, 16초 음원과 92마디 악보.
        pitch = np.zeros((3201, 96))
        lead = [(i, 60+i%7, .5) for i in range(31)] + [(31, 72, 2)]
        for at, key, _ in lead:
            i = int(at * 100) + 50
            pitch[i:i+36, key] = 1
        future = [(i, 88, .5) for i in range(32, 368)]
        parts = [lead + future, [(0, 36, 32)] + future, [(1, 60, 31)] + future]
        bpm, grid, end, fitted = arrange.fit_score(parts, 120, 16, pitch, None, quartet=True)
        self.assertAlmostEqual(bpm, 120., delta=.2)
        self.assertAlmostEqual(grid[0], .25, delta=.07)
        self.assertAlmostEqual(end, 31.5, delta=.15)
        self.assertEqual([len(part) for part in fitted], [32, 1, 1])
        for part in fitted:
            self.assertAlmostEqual(part[-1][0] + part[-1][2], end)
        self.assertEqual(parts[0][-1][0], 367)

    def test_meter_for_repeated_phrases(self):
        self.assertEqual(arrange.bar_length("X:1\nM: 6/8\nK:C"), 3)
        self.assertEqual(arrange.bar_length("M:C|"), 4)
        bar = arrange.bar_length("M:2/4")
        parts = [[(0, 60, 5)], [(0, 36, 1)], [(1, 60, 1)]]
        pitch = np.zeros((1201, 96))
        _, _, _, (_, bass, _) = arrange.fit_score(
            parts, 120, 6, pitch, None, quartet=True, bar=bar)
        self.assertEqual([at for at, _, _ in bass], [0, 6])

    def test_short_score_repeats_parts_on_shared_barlines(self):
        flux = np.zeros(2101)
        flux[::100] = 1
        parts = [[(1, 72, 2), (5, 74, 1)], [(0, 36, 1)], [(1, 60, 6.5)]]
        _, _, end, (lead, bass, chords) = arrange.fit_score(
            parts, 120, 10.5, None, flux, quartet=False)
        self.assertAlmostEqual(end, 21, delta=.1)
        self.assertEqual([at for at, _, _ in bass], [0, 8, 16])
        self.assertEqual([at for at, _, _ in chords], [1, 9, 17])
        self.assertEqual(lead[:5], parts[0] + [(9, 72, 2), (13, 74, 1), (17, 72, 2)])
        self.assertAlmostEqual(chords[-1][2], end-17)

    def test_do_not_fill_short_release_or_invent_missing_melody(self):
        pitch = np.zeros((1701, 96))
        parts = [[(0, 72, 1)], [(0, 36, 1)], [(1, 60, 14.5)]]
        _, _, _, fitted = arrange.fit_score(parts, 120, 8.5, pitch, None, quartet=True)
        self.assertEqual(fitted, parts)
        with self.assertRaisesRegex(ValueError, "No melody"):
            arrange.fit_score([[(18, 72, 1)], *parts[1:]], 120, 8.5, pitch, None, quartet=True)
        with self.assertRaisesRegex(ValueError, "tempo"):
            arrange.fit_score(parts, 0, 8.5, pitch, None, quartet=True)

    def test_reject_unrelated_tone(self):
        t = np.arange(arrange.RATE) / arrange.RATE
        x = np.cos(2*np.pi*440*t) + np.cos(2*np.pi*587*t)
        wavelet = arrange.isolate(x, 0, 69, "wind")
        def magnitude(hz):
            return abs(wavelet @ np.exp(2j*np.pi*hz*t[:len(wavelet)]))
        self.assertGreater(magnitude(440), 100*magnitude(587))

    def test_no_chords(self):
        with self.assertRaisesRegex(ValueError, "chord symbols"):
            arrange.voices({"tracks": [{"notes": [{"at": 0, "key": 60}]}]})

    @unittest.skipUnless(all(shutil.which(s) for s in ("abc2midi", "ffmpeg", "cargo")),
                         "Requires abc2midi, ffmpeg and cargo")
    def test_embedded_roundtrip(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            abc = base/"test.abc"
            abc.write_text('X:1\nM:4/4\nL:1/8\nQ:1/4=120\nK:C\n"C"c2e2g2e2|"G"d2g2d2g2|\n</abc>\n')
            mix = base/"test.wav"
            t = np.arange(arrange.RATE//2)/arrange.RATE
            pcm = np.concatenate([
                (.35*np.sin(2*np.pi*arrange.HZ[k]*t) + .2*np.sin(2*np.pi*arrange.HZ[b]*t))
                * np.exp(-5*t) for k, b in zip([72,76,79,76,74,79,74,79], [36]*4+[43]*4)
            ])
            with wave.open(str(mix), "wb") as wav:
                wav.setparams((1, 2, arrange.RATE, 0, "NONE", ""))
                wav.writeframes((pcm*32767).astype("<i2").tobytes())
            out = base/"out"
            arrange.generate(abc, mix, out, "검증")
            self.assertEqual({p.suffix for p in out.iterdir()}, {".amm", ".flac"})
            with ZipFile(out/"arranged.amm") as z:
                song = json.loads(z.read("song.json"))
                self.assertGreaterEqual(len(song["tracks"]), 2)
                self.assertTrue(all(t["notes"] for t in song["tracks"]))
                for i, sample in enumerate(song["samples"]):
                    self.assertLess(sample["frames"], sample["rate"])
                    self.assertEqual(len(z.read(f"samples/{i}.pcm")), sample["frames"]*2)
            self.assertGreater(abs(arrange.read_mix(out/"arranged.flac")).max(), .01)
            jazz = base/"quartet"
            arrange.generate(abc, mix, jazz, "재즈 검증", quartet=True)
            with ZipFile(jazz/"arranged.amm") as z:
                song = json.loads(z.read("song.json"))
                self.assertTrue(all(t["name"] in {p[0] for p in arrange.QUARTET.values()}
                                    for t in song["tracks"]))
                lead = song["patches"][song["tracks"][0]["patch"]]
                self.assertEqual((lead["family"], lead["mode"]), ("Keys", "Gate"))
                self.assertGreater(len(z.read("samples/0.pcm")), 2*arrange.RATE)
            # 잘라 둔 입력 없이 전체 ABC → MIDI → AMM → 실제 렌더까지 확인한다.
            long_score = base/"long.abc"
            full = abc.read_text().replace('</abc>', '"C"c8|"G"g8|'*12 + '\n</abc>')
            long_score.write_text(full)
            for quartet in (False, True):
                directory = base/f"long-{quartet}"
                arrange.generate(long_score, mix, directory, "길이 보정", quartet=quartet)
                with ZipFile(directory/"arranged.amm") as z:
                    song = json.loads(z.read("song.json"))
                end = max(n["at"] + n["len"] for t in song["tracks"] for n in t["notes"])
                self.assertGreater(end * 60/song["bpm"], 3.5)
                self.assertLessEqual(end * 60/song["bpm"], 4.00001)
                self.assertAlmostEqual(song["bpm"], 120, delta=6)
            self.assertEqual(long_score.read_text(), full)
            with self.assertRaises(FileExistsError):
                arrange.generate(abc, mix, out, "보존")


if __name__ == "__main__":
    unittest.main()
