"""Synthetic hybrid selection and native embedded-instrument checks."""
from copy import deepcopy
import json
from pathlib import Path
import shutil
import sys
import tempfile
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_arrange as arrange
import ace_hybrid as hybrid


class HybridTests(unittest.TestCase):
    def test_trailing_noise_is_not_an_extra_verse(self):
        t = np.arange(12 * arrange.RATE) / arrange.RATE
        mix = np.sin(2*np.pi*440*t)
        mix[6*arrange.RATE:] *= .002
        hybrid.check_duration(mix, 6.)
        mix[10*arrange.RATE:10*arrange.RATE+hybrid.WINDOW] *= 100
        with self.assertRaisesRegex(ValueError, "duration"):
            hybrid.check_duration(mix, 6.)
        with self.assertRaisesRegex(ValueError, "duration"):
            hybrid.check_duration(mix, 14.)

    def test_best_is_mixed(self):
        rate = arrange.RATE
        t = np.arange(rate*2)/rate

        def voice(hz):
            return np.sin(2*np.pi*hz*t) * (.55+.4*np.cos(5*t))

        pairs = [(voice(310), voice(850)), (voice(6700), voice(5200))]
        ref = pairs[0][0]+pairs[1][1]
        rows = hybrid.rank(ref, pairs, 2.)
        self.assertEqual(len(rows), 4)
        self.assertEqual(rows[0]["stages"], (3, 4))
        self.assertAlmostEqual(rows[0]["score"], 1.)

    def test_identical_candidates_keep_original(self):
        tone = np.sin(np.arange(arrange.RATE)*.2)
        self.assertEqual(hybrid.rank(tone, [(tone, tone)], 1.)[0]["stages"], (3,))

    def test_incompatible_scores(self):
        tracks = arrange.make_tracks({"wind": [(0., 69, .5, .8)], "tap": [(0., 60, .1, .7)]}, [0, 1], 120)
        a = dict(tracks=tracks, bpm=120)
        b = deepcopy(a)
        b["tracks"][1]["notes"][0]["key"] = 44
        self.assertAlmostEqual(hybrid.check_scores(a,b), .5)
        for change in (dict(at=.2), dict(key=67), dict(len=.9)):
            with self.subTest(change=change), self.assertRaises(ValueError):
                b = deepcopy(a)
                b["tracks"][0]["notes"][0].update(change)
                hybrid.check_scores(a,b)

    @unittest.skipUnless(shutil.which("cargo"), "Cargo required")
    def test_combine_preserves_dependencies_and_sharing(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            paths = [base/"a.amm", base/"b.amm"]
            for i,path in enumerate(paths):
                patch = dict(root=69, sample=0, name=f"root{i}", family="Wind", attack=.002, release=.05,
                             gain=.5, mode="Gate", points=[0,0,4800,4800], crossfade=0, auxiliary=False)
                samples = [dict(rate=24000, channels=1, format="I16", frames=4800, codec="zstd",
                                source=f"source{i}-{j}") for j in range(2)]
                pcm = [(np.sin(np.arange(4800)*(.07+.02*i+.01*j))*15000).astype("<i2").tobytes()
                       for j in range(2)]
                patches = [dict(patch, keymap={"69":1}), dict(patch, name="aux", sample=1, auxiliary=True)]
                tracks = arrange.make_tracks({r:[(0.,69,.2,.6)] for r in ("wind","arp","pluck")}, [0]*3, 120)
                song = dict(title="test", bpm=120, version=1, tracks=tracks, patches=patches,
                            samples=samples, controls=[], details=None, song_info={})
                arrange.archive(path, song, pcm)
            pairs = hybrid.solos(paths, list(map(hybrid.manifest, paths)), base)
            self.assertEqual(len(pairs), 3)
            for first, second in pairs:
                self.assertFalse(np.array_equal(first, second))
            out = base/"hybrid.amm"
            hashes = json.loads(hybrid.helper(out, action="Combine", sources=list(map(str, paths)),
                                             use_second=[True, False, True]))
            self.assertEqual(hashes[0], hashes[2])
            self.assertNotEqual(hashes[0], hashes[1])
            hybrid.helper(out, action="Verify", hashes=hashes)
            song = hybrid.manifest(out)
            self.assertEqual([t["patch"] for t in song["tracks"]], [2,0,2])
            self.assertEqual(song["patches"][2]["keymap"]["69"], 3)
            self.assertEqual(len(song["samples"]), 4)


if __name__ == "__main__":
    unittest.main()
