import sys
from pathlib import Path
import unittest

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ace_transcribe import melody
from ace_lego import isolate_region, adjust_register


class LegoTests(unittest.TestCase):
    def test_register_shift_preserves_intervals_and_bounds(self):
        notes = [dict(key=k) for k in (67, 78, 86)]
        self.assertEqual(adjust_register(notes, None), 0)
        self.assertEqual(adjust_register(notes, 51), -24)
        self.assertEqual([n["key"] for n in notes], [43, 54, 62])
        self.assertEqual(adjust_register([dict(key=1), dict(key=125)], 24), 0)

    def test_lego_mask_excludes_mix_and_keeps_absolute_time(self):
        pcm = np.ones((24000, 2))
        stem = isolate_region(pcm, 12000, .5, 1.75)
        self.assertTrue(np.all(pcm == 1))
        self.assertEqual(stem.shape, pcm.shape)
        self.assertTrue(np.all(stem[6000:21000] == 1))
        self.assertFalse(stem[:6000].any() or stem[21000:].any())

    def test_rests_tempo_changes_and_tail(self):
        t = np.arange(48000) / 48000
        a = np.sin(2*np.pi*440*t)
        b = np.sin(2*np.pi*523.25*t)
        samples = np.r_[a, 0*t, b, 0*t, a]
        notes = melody(np.column_stack((samples, samples)), 48000, "strings",
                       [(0, 0), (1, 2), (3, 4)])
        self.assertEqual([n["key"] for n in notes], [69, 72])
        self.assertAlmostEqual(notes[0]["len"], 2, delta=.06)
        self.assertAlmostEqual(notes[1]["at"], 3, delta=.06)
        self.assertAlmostEqual(notes[1]["at"] + notes[1]["len"], 4)
        self.assertTrue(all(0 < n["strength"] <= 1 and n["patch"] is None for n in notes))

    def test_bass_with_strong_second_harmonic(self):
        phase = 2*np.pi*55*np.arange(12000)/12000
        samples = .6*np.sin(phase) + np.sin(2*phase) + .4*np.sin(3*phase)
        notes = melody(samples, 12000, "bass", [(0, 0), (1, 1)])
        self.assertEqual([n["key"] for n in notes], [33])

    def test_vibrato_is_a_single_note(self):
        t = np.arange(12000)/12000
        samples = np.sin(2*np.pi*440*t + 1.9*np.sin(2*np.pi*6*t))
        notes = melody(samples, 12000, "strings", [(0, 0), (1, 2)])
        self.assertEqual([n["key"] for n in notes], [69])

    def test_silence(self):
        self.assertEqual(melody(np.zeros(48000), 48000, "strings", [(0, 0), (1, 1)]), [])


if __name__ == "__main__":
    unittest.main()
