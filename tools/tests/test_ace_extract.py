"""추론 없는 워커 계약 검사. 음질 판정은 별도 실제 모델 실행이 필요하다."""
from contextlib import nullcontext
from pathlib import Path
import sys
from tempfile import TemporaryDirectory
from types import SimpleNamespace
import unittest
from unittest.mock import Mock, patch

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import ace_extract


class ExtractTests(unittest.TestCase):
    def run_mock(self, dest, pcm, tracks, mix=None):
        handler = Mock()
        handler.process_src_audio.return_value.float.return_value.cpu.return_value.numpy.return_value = mix
        tensor = Mock()
        tensor.float.return_value.cpu.return_value.numpy.return_value = pcm
        handler.generate_music.return_value = {
            "success": True, "audios": [{"tensor": tensor, "sample_rate": 48000}],
        }
        sf = Mock()
        sf.info.return_value.duration = 1.0
        modules = {
            "acestep.constants": SimpleNamespace(TRACK_NAMES=["drums", "bass"]),
            "torch": SimpleNamespace(inference_mode=nullcontext),
            "soundfile": sf,
        }
        with patch.dict(sys.modules, modules), patch.object(ace_extract, "local_handler", return_value=handler) as init:
            ace_extract.extract(dest, dest/"source.wav", dest, tracks, raw=mix is None)
            init.assert_called_once()
        return handler.generate_music.call_args_list, sf.write.call_args_list

    def test_shared_handler_and_exact_length(self):
        with TemporaryDirectory() as tmp:
            dest = Path(tmp)
            calls, files = self.run_mock(dest, np.ones((2, 47000)), ["bass", "drums"])
            self.assertEqual([c.kwargs["captions"] for c in calls], ["bass", "drums"])
            for i, call in enumerate(calls):
                self.assertEqual(call.kwargs["task_type"], "extract")
                path, frames, rate = files[i].args
                self.assertEqual((path, frames.shape, rate), (dest/f"{i}.wav", (48000, 2), 48000))
                self.assertFalse(frames[-1000:].any())
            self.assertEqual((dest/"progress").read_text(), "2")

    def test_fail_closed(self):
        with TemporaryDirectory() as tmp:
            for pcm, targets in [(np.zeros((2, 8000)), ["drums"]),
                                 (np.full((2, 48000), np.nan), ["bass"]),
                                 (np.ones((2, 48000)), ["unsupported"])]:
                with self.assertRaises(ValueError):
                    self.run_mock(Path(tmp), pcm, targets)

    def test_weak_estimate_is_replaced_only_with_labelled_dsp(self):
        with TemporaryDirectory() as tmp:
            dest = Path(tmp)
            tone = .18*np.sin(2*np.pi*110*np.arange(48000)/48000)
            stereo = np.stack((tone, -tone))
            _, files = self.run_mock(dest, np.zeros_like(stereo), ["bass"], stereo)
            output = files[0].args[1]
            self.assertEqual((dest/"0.hpss").read_text(), "-200.0")
            self.assertGreater(np.std(output), .06)
            np.testing.assert_allclose(output[:, 0], -output[:, 1], atol=1.e-6)

    def test_mixture_phase_rejects_a_generated_note_outside_the_song(self):
        length = 135001
        t = np.arange(length)/48000
        lead = .2*np.sin(2*np.pi*440*t)
        mix = np.column_stack((lead, .5*lead))
        mix[:12000] = 0
        guess = np.column_stack((lead, lead)) + .25*np.sin(2*np.pi*2000*t)[:, None]
        result = ace_extract.anchored_part(mix, guess, 48000, "vocals")
        self.assertEqual(result.shape, mix.shape)
        np.testing.assert_allclose(result[:7000], 0., atol=1.e-6)
        np.testing.assert_allclose(result[:, 0], result[:, 1]*2, atol=1.e-6)
        self.assertLess(np.std((result-mix)[16000:-4096]), .005)

    def test_transient_and_bass_masks_improve_over_mixture(self):
        t = np.arange(48000*3)/48000
        bass = .18*np.sin(2*np.pi*98*t)
        drums = .35*np.exp(-35*(t % .32))*np.random.default_rng(1).normal(size=len(t))
        mix = (bass + drums)[:, None]
        for name, target in (("drums", drums), ("bass", bass)):
            guess = np.roll(target, 180)[:, None]*.3
            output = ace_extract.anchored_part(mix, guess, 48000, name)[:, 0]
            self.assertGreater(np.corrcoef(target, output)[0, 1],
                               np.corrcoef(target, mix[:, 0])[0, 1])
