"""Check AMI matching with synthetic samples, independent of installed banks."""
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest
import wave
from zipfile import ZIP_ZSTANDARD, ZipFile

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_arrange as arrange
import ami_match as match


class MatchTests(unittest.TestCase):
    def test_keys(self):
        self.assertIn(44, match.candidates("Drum Kit [128:0]", "tap"))
        self.assertFalse(match.candidates("Bell Singer [127:46]", "arp"))
        self.assertFalse(match.candidates("Noise [64:73]", "wind"))
        self.assertEqual(match.candidates("플루트", "wind"), [None])

    def test_quartet_candidates(self):
        for role, (name, *_) in arrange.QUARTET.items():
            self.assertEqual(match.ROLES[name], role)
        self.assertTrue(match.candidates("Grand [0:0]", "piano"))
        self.assertTrue(match.candidates("Rhodes [0:4]", "keys"))
        self.assertFalse(match.candidates("Flute [0:73]", "piano"))
        self.assertTrue(match.candidates("Jazz Guitar [0:26]", "comp"))
        self.assertFalse(match.candidates("Harp [0:46]", "comp"))
        self.assertTrue(match.candidates("Acoustic Bass [0:32]", "jazz_bass"))

    def test_feature_distance(self):
        t = np.arange(match.BINS)/arrange.RATE
        tone = np.sin(2*np.pi*440*t)
        bright = tone + .8*np.sin(2*np.pi*880*t)
        target = match.features(tone, 69, "wind", True)
        quiet = match.features(tone*.05, 69, "wind")
        self.assertLess(np.linalg.norm(quiet-target), .001)
        self.assertGreater(np.linalg.norm(match.features(bright, 69, "wind")-target), .2)

    @unittest.skipUnless(shutil.which("ffmpeg") and shutil.which("cargo"), "ffmpeg and Cargo required")
    def test_standalone(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            source, mix, bank = base/"input.amm", base/"ref.wav", base/"test.ami"
            rate = arrange.RATE
            t = np.arange(rate//2)/rate
            sine = np.sin(2*np.pi*440*t)
            raw = np.tile((sine*13000).astype("<i2"), 6)
            with wave.open(str(mix), "wb") as w:
                w.setparams((1, 2, rate, 0, "NONE", ""))
                w.writeframes(raw.tobytes())
            data = dict(rate=rate, channels=1, format="I16", frames=len(t), codec="zstd")
            patch = dict(root=69, sample=0, family="Wind", attack=.002, release=.05, gain=.5,
                         mode="Gate", points=[0, 0, len(t), len(t)], crossfade=0, auxiliary=False)
            events = {"wind": [(i*.5, 69, .4, .8) for i in range(5)]}
            song = dict(version=1, patches=[dict(patch, name="original")], samples=[dict(data, source="original")],
                        title="Test", bpm=120, tracks=arrange.make_tracks(events, [0], 120),
                        controls=[], details=None, song_info={})
            arrange.archive(source, song, [raw[:len(t)].tobytes()])
            # The first preset is brighter. The second one's keymap must survive compaction.
            patches = [dict(patch, name="A [0:73]"), dict(patch, name="B [0:73]", keymap={"69": 2}),
                       dict(patch, name="aux", sample=1, auxiliary=True), dict(patch, name="Custom bell")]
            with ZipFile(bank, "x", ZIP_ZSTANDARD) as z:
                z.writestr("instruments.json", json.dumps(dict(version=1, roots=[0, 1, 3], patches=patches,
                            samples=[dict(data, source=s) for s in ["bright", "sine"]])))
                z.writestr("samples/0.pcm", ((sine+np.sin(2*np.pi*880*t))*12000).astype("<i2").tobytes())
                z.writestr("samples/1.pcm", raw[:len(t)].tobytes())
                z.writestr("credits/readme", "test")
            out = base/"matched"
            match.generate(source, mix, out, [bank])
            result = match.manifest(out/"arranged.amm")
            self.assertEqual(result["patches"][0]["name"], "B [0:73]")
            self.assertEqual(result["patches"][0]["keymap"]["69"], 1)
            self.assertEqual(len(result["samples"]), 2)
            self.assertEqual(len(result["tracks"][0]["notes"]), 5)
            self.assertEqual(len(list(out.glob("*.ami"))), 0)
            with ZipFile(out/"arranged.amm") as z:
                self.assertEqual(z.read("credits/test/credits/readme"), b"test")
            self.assertGreater(abs(arrange.read_mix(out/"arranged.flac")).max(), .01)
            # A fixed, non-GM instrument bypasses the name heuristic. A changed
            # bank or patch must fail instead of falling back to a different sound.
            fixed = {"wind": [bank.name, 2, "Custom bell"]}
            match.generate(source, mix, base/"fixed", [bank], fixed)
            pinned = match.manifest(base/"fixed/arranged.amm")
            self.assertEqual(pinned["patches"][0]["name"], "Custom bell")
            self.assertEqual(len(pinned["samples"]), 1)
            fixed["wind"][2] = "Replaced"
            with self.assertRaisesRegex(ValueError, "No audible AMI candidate"):
                match.generate(source, mix, base/"stale", [bank], fixed)
            with self.assertRaises(FileExistsError):
                match.generate(source, mix, out, [bank])


if __name__ == "__main__":
    unittest.main()
