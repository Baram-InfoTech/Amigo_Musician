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
            with self.assertRaises(FileExistsError):
                arrange.generate(abc, mix, out, "보존")


if __name__ == "__main__":
    unittest.main()
