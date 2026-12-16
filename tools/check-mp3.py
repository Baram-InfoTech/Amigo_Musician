"""개발 전용. mp3_reference_clips의 출력과 같은 PCM의 LAME 두 설정을 비교한다."""
import argparse
import csv
import re
import shutil
import subprocess
import tempfile
import wave
from pathlib import Path

import numpy as np

RATE = 48000
CLIPS = ("swan", "sugar", "fifth", "piano", "city", "tracker", "chopin",
         "jingle", "parallax", "noel")


def run(*args, data=None):
    return subprocess.run(args, input=data, check=True, stdout=subprocess.PIPE).stdout


def reference_mp3(x, path, flags):
    # 이전 실행 경로의 부호 있는 24비트 반올림과 채널 모드를 그대로 재현한다.
    v = np.copysign(np.floor(np.abs(x) * 8388608 + 0.5), x)
    pcm = np.clip(v, -8388608, 8388607).astype("<i4").view("u1").reshape(-1, 4)
    run("lame", "--silent", *flags, "-r", "--bitwidth", "24", "--signed",
        "--little-endian", "-s", "48", "-", path, data=pcm[:, :3].tobytes())


def decode(path):
    raw = run("ffmpeg", "-nostdin", "-v", "error", "-xerror", "-i", path,
              "-f", "f32le", "pipe:1")
    y = np.frombuffer(raw, "<f4").reshape(-1, 2).astype(float)
    # 독립 디코더의 정수 출력과 비교한다. 0 dBFS를 넘는 값은 정수 범위에 맞춘다.
    with tempfile.TemporaryDirectory() as folder:
        wav = Path(folder) / "decoded.wav"
        run("lame", "--silent", "--decode", path, wav)
        with wave.open(str(wav)) as f:
            if (f.getframerate(), f.getnchannels(), f.getsampwidth()) != (RATE, 2, 2):
                raise ValueError(f"{path} unexpected format")
            alt = np.frombuffer(f.readframes(f.getnframes()), "<i2").reshape(-1, 2)
    if y.shape != alt.shape or not np.isfinite(y).all():
        raise ValueError(f"{path} decoder mismatch")
    peak = np.max(np.abs(np.clip(y * 32768, -32768, 32767) - alt))
    if peak > 4:
        raise ValueError(f"{path} decoder difference {peak:.2f} LSB")
    return y, peak


def spectrum(x):
    windows = np.lib.stride_tricks.sliding_window_view(x, 2048, axis=0)[::1024]
    return np.abs(np.fft.rfft(windows * np.hanning(2048), axis=-1)) ** 2


def db(ratio):
    return 10 * np.log10(np.maximum(ratio, 1e-30))


def loudness(path):
    result = subprocess.run(
        ["ffmpeg", "-nostdin", "-hide_banner", "-nostats", "-i", path, "-af",
         "ebur128=peak=true:framelog=verbose", "-f", "null", "-"],
        stderr=subprocess.PIPE, text=True, check=True)
    summary = result.stderr.split("Summary:")[-1]
    return tuple(float(re.search(label + r":\s*([-0-9.]+)", summary)[1])
                 for label in ("I", "Peak"))


def measure(x, path, original_lufs):
    y, peak = decode(path)
    if y.shape != x.shape:
        raise ValueError(f"{path} wrong sample count {len(y)} vs {len(x)}")
    for a, b in zip(x.T, y.T):
        if np.argmax(np.fft.irfft(np.fft.rfft(a) * np.conj(np.fft.rfft(b)))) != 0:
            raise ValueError(f"{path} sample offset")
    f, e = spectrum(x), spectrum(y - x)
    band = (np.fft.rfftfreq(2048, 1 / RATE) >= 8000) & (np.fft.rfftfreq(2048, 1 / RATE) < 16000)
    windows = db(f.sum(axis=(1, 2)) / (e.sum(axis=(1, 2)) + 1e-30))
    lufs, true_peak = loudness(path)
    return dict(file=path.name, bytes=path.stat().st_size, frames=len(y),
                snr_db=db(np.sum(x*x) / np.sum((x-y)**2)),
                snr_p05_db=np.percentile(windows, 5),
                snr_8_16k_db=db(f[:, :, band].sum() / e[:, :, band].sum()),
                rms_delta_db=db(np.sum(y*y) / np.sum(x*x)),
                loudness_delta_lu=round(lufs - original_lufs, 1), true_peak_dbtp=true_peak,
                peak_dbfs=db(np.max(y*y)), decoder_peak_lsb=peak)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("source", type=Path)
    parser.add_argument("output", type=Path, help="새로 만들 청취용 폴더")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=False)
    rows = []
    for name in CLIPS:
        raw = args.source / f"{name}.f32le"
        x = np.fromfile(raw, "<f4").reshape(15 * RATE, 2).astype(float)
        run("ffmpeg", "-nostdin", "-v", "error", "-f", "f32le", "-ar", str(RATE),
            "-ac", "2", "-i", raw, "-c:a", "pcm_f32le", args.output / f"{name}.wav")
        original_lufs, _ = loudness(args.output / f"{name}.wav")
        for suffix, flags in (("amigo", None), ("v2", ["-V", "2", "-m", "s"]),
                              ("320", ["-b", "320", "-m", "s"]), ("joint", ["-b", "320"])):
            path = args.output / f"{name}.{suffix}.mp3"
            if flags:
                reference_mp3(x, path, flags)
            else:
                shutil.copyfile(args.source / f"{name}.mp3", path)
            row = measure(x, path, original_lufs)
            print(f"{path.name:20} {row['bytes']:7} B  SNR {row['snr_db']:5.2f} dB"
                  f"  8–16 kHz {row['snr_8_16k_db']:5.2f} dB  RMS {row['rms_delta_db']:+.4f} dB")
            rows.append(row)
    with (args.output / "metrics.csv").open("x", newline="", encoding="utf-8") as stream:
        writer = csv.DictWriter(stream, fieldnames=rows[0])
        writer.writeheader()
        writer.writerows(rows)
    for row in rows[::4]:
        if (row["snr_db"] < 30 or abs(row["rms_delta_db"]) > 0.1
                or abs(row["loudness_delta_lu"]) > 0.2 or row["true_peak_dbtp"] > 0):
            raise ValueError(f"quality regression {row}")


if __name__ == "__main__":
    main()
