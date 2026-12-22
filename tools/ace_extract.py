"""ACE-Step Base의 로컬 extract 작업. 한 번 초기화한 모델로 선택한 파트를 순차 처리."""
from pathlib import Path
import sys

from ace_lego import local_handler


def anchored_part(mix, prediction, rate, track, *, fallback=False):
    """모델과 신호 분석을 바탕으로 원음에서 해당 성분을 꺼낸다. 좌우에는 동일한 마스크를 쓴다."""
    import numpy as np

    if mix.shape != prediction.shape or not len(mix) or not np.isfinite(mix).all():
        raise ValueError("Invalid source geometry")
    # 생성 모델이 파형을 새로 만들면 어택과 위상이 원래 연주에서 벗어날 수 있다.
    # 출력은 원본 복소 스펙트럼에 0~1의 가중치만 곱해 복원한다.
    n = 4096
    hop = n // 4
    window = np.hanning(n + 1)[:-1].astype(np.float32)
    length = len(mix)
    result = np.zeros_like(mix, dtype=np.float32)
    bins = np.fft.rfftfreq(n, 1 / rate)
    # 약 0.35초 동안 이어지는 저역과 짧게 여러 주파수를 때리는 소리를 구별한다.
    radius = 8
    count = (length + n - 1) // hop
    def spectrum(data, first, last):
        start, end = first * hop - n + hop, last * hop
        padded = np.zeros((end-start, data.shape[1]), np.float32)
        lo, hi = max(start, 0), min(end, length)
        padded[lo-start:hi-start] = data[lo:hi]
        frames = np.lib.stride_tricks.sliding_window_view(padded, n, axis=0)[::hop]
        return np.fft.rfft(frames * window, axis=-1)
    def power(x):
        return (x.real**2 + x.imag**2).mean(axis=1)
    def median(p, axis):
        return np.median(np.lib.stride_tricks.sliding_window_view(p, 2*radius+1, axis=axis), axis=-1)

    for first in range(0, count, 64):
        last = min(first + 64, count)
        source = spectrum(mix, first-radius, last+radius)
        p = power(source)
        middle = p[radius:-radius]
        # 양옆 한 프레임을 함께 읽어 64프레임 처리 경계에서도 같은 평활화를 적용한다.
        nearby = power(spectrum(prediction, first - 1, last + 1))
        # 주변 프레임도 함께 보아 모델의 작은 시간 오차가 드문드문 구멍을 내지 않게 한다.
        stem = (nearby[:-2] + 2 * nearby[1:-1] + nearby[2:]) * .25
        weight = np.minimum(1., np.sqrt(stem / (middle + 1.e-12)))
        if track in ("drums", "bass"):
            sustained = median(p, 0)
            attack = median(np.pad(middle, ((0, 0), (radius, radius)), mode="edge"), 1)
            transient = attack / (attack + sustained + 1.e-12)
            prior = transient if track == "drums" else (1.-transient) / (1.+(bins/320.)**6)
            weight = prior if fallback else .35 * weight + .65 * prior
        reconstructed = np.fft.irfft(source[radius:-radius] * weight[:, None, :], axis=-1)
        # 75% 겹친 주기 Hann 창 제곱의 합은 1.5다. 양 끝도 패딩 후 동일하게 처리한다.
        for i, frame in enumerate(reconstructed):
            start = (first+i)*hop - n + hop
            lo, hi = max(start, 0), min(start+n, length)
            result[lo:hi] += (frame * (window / 1.5)).T[lo-start:hi-start]
    return result


def signal_db(x):
    import numpy as np
    # DC 오프셋을 빼고 좌우 에너지를 각각 센다. 역상 스테레오도 무음으로 오판하지 않는다.
    # 긴 곡도 실수 배정밀도 복사본 전체를 만들지 않는다.
    mean = np.mean(x, axis=0, dtype=np.float64)
    energy = 0.
    for at in range(0, len(x), 65536):
        centered = x[at:at+65536] - mean
        energy += np.sum(centered * centered)
    return float(10 * np.log10(max(1.e-20, energy / x.size)))


def extract(root, source, output, tracks, *, raw=False):
    handler = local_handler(root, source)
    from acestep.constants import TRACK_NAMES
    import numpy as np
    import soundfile as sf
    import torch

    duration = sf.info(source).duration
    if not tracks or any(track not in TRACK_NAMES for track in tracks):
        raise ValueError("Unsupported stem")
    with torch.inference_mode():
        # 모델이 입력에 사용하는 48 kHz 변환을 그대로 재사용한다.
        mix = None
        if not raw:
            source_tensor = handler.process_src_audio(str(source))
            if source_tensor is None:
                raise ValueError("Cannot read extract source")
            mix = source_tensor.float().cpu().numpy().T
            limit = max(-80., signal_db(mix) - 40.)
        for number, track in enumerate(tracks):
            result = handler.generate_music(
                task_type="extract", src_audio=str(source), captions=track,
                instruction=f"Extract the {track.upper()} track from the audio:",
                vocal_language="unknown", lyrics="", audio_duration=duration,
                seed=42, use_random_seed=False, batch_size=1,
                inference_steps=32, guidance_scale=7., shift=3.)
            if not result.get("success"):
                raise RuntimeError(result.get("error") or result.get("status_message"))
            audio = result["audios"][0]
            rate = audio["sample_rate"]
            frames = round(rate * duration)
            pcm = audio["tensor"].float().cpu().numpy().T[:frames]
            if (pcm.ndim != 2 or not np.isfinite(pcm).all()
                    or len(pcm) < frames - rate // 4 or not len(pcm)):
                raise ValueError(f"{track}: invalid or silent output")
            # 모델 출력의 상대 음량과 길이를 유지한다. 부족한 마지막 패딩만 무음으로 채운다.
            if len(pcm) < frames:
                pcm = np.pad(pcm, ((0, frames-len(pcm)), (0, 0)))
            if mix is not None:
                if rate != 48000 or abs(len(mix) - frames) > 1:
                    raise ValueError("Unexpected ACE-Step sample rate or duration")
                original = mix[:frames]
                if len(original) < frames:
                    original = np.pad(original, ((0, 1), (0, 0)))
                level = signal_db(pcm)
                weak = level < limit
                # 약한 AI 출력을 증폭하지 않는다. 드럼과 베이스에만 별도 표시한
                # 신호 처리 결과를 제공하고, 나머지 파트는 앱의 무음 검사에 맡긴다.
                if weak and track in ("drums", "bass"):
                    (output/f"{number}.hpss").write_text(f"{level:.1f}", encoding="ascii")
                if not weak or track in ("drums", "bass"):
                    pcm = anchored_part(original, pcm, rate, track, fallback=weak)
            sf.write(output/f"{number}.wav", pcm, rate, subtype="FLOAT")
            (output/"progress").write_text(str(number+1), encoding="ascii")


if __name__ == "__main__":
    tracks = sys.argv[4:]
    raw = tracks[:1] == ["--raw"]
    extract(*map(Path, sys.argv[1:4]), tracks[1:] if raw else tracks, raw=raw)
