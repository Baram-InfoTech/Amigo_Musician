"""Convert the dominant melody in a Lego stem to AMM note events."""
import numpy as np


def melody(pcm, rate, family, timeline):
    """timeline contains (seconds, score beat) pairs at each tempo change."""
    if pcm.ndim == 2:
        pcm = pcm.mean(axis=1)
    # The model outputs 48 kHz. Average before decimation to reduce aliasing.
    factor = max(1, rate // 12000)
    mono = pcm[:len(pcm)//factor*factor].reshape(-1, factor).mean(axis=1)
    rate /= factor
    hop = round(rate * .01)
    size = 2048 if family == "bass" else 1024
    fft = size * 4
    keys = np.arange(27, 70) if family == "bass" else np.arange(38, 99)
    freq = 440 * 2. ** ((keys - 69) / 12)
    # Score the fundamental together with its first overtones. Allow small
    # detuning, especially on bowed strings, without treating vibrato as notes.
    partials = freq[:, None, None] * np.arange(1, 7)[None, :, None]
    bins = np.rint(partials * np.array([.984, 1., 1.016]) * fft / rate).astype(int)
    bins[bins >= fft//2] = 0
    windows = np.lib.stride_tricks.sliding_window_view(np.pad(mono, size//2), size)[::hop]
    energy = np.empty(len(windows))
    salience = np.empty((len(windows), len(keys)))
    taper = np.hanning(size)
    for start in range(0, len(windows), 128):
        block = windows[start:start+128]
        span = slice(start, start+len(block))
        energy[span] = block.std(axis=1)
        spec = abs(np.fft.rfft((block - block.mean(axis=1, keepdims=True))*taper, fft))
        spec[:, 0] = 0
        harmonics = spec[:, bins].max(axis=3)
        salience[span] = harmonics @ np.array([1., .72, .55, .4, .32, .24])

    reference = max(1e-6, np.percentile(energy, 95))
    audible = energy > max(.055 * reference, 1e-5)
    salience /= np.maximum(1e-8, salience.max(axis=1, keepdims=True))
    salience[~audible] = 0.
    # Dynamic programming with a fixed cost to change pitch. Reset at rests.
    score = np.zeros(len(keys))
    previous = np.zeros_like(salience, dtype=np.int16)
    indices = np.arange(len(keys))
    for i, row in enumerate(salience):
        best = score.argmax()
        switch = score[best] - 2.4
        previous[i] = np.where(score < switch, best, indices) if audible[i] else best
        score = np.maximum(score, switch) + row if audible[i] else np.zeros(len(keys))
    path = np.zeros(len(windows), dtype=int)
    k = score.argmax()
    for i in reversed(range(len(path))):
        if audible[i]:
            path[i] = keys[k]
        k = previous[i, k]

    seconds, beats = np.asarray(timeline).T
    cuts = np.r_[0, np.flatnonzero(np.diff(path))+1, len(path)]
    positions = np.interp(cuts * hop / rate, seconds, beats)
    notes = []
    last_end = -100
    for i, (a, b) in enumerate(zip(cuts, cuts[1:])):
        if not path[a] or b-a < 12:
            continue
        start, end = map(float, positions[i:i+2])
        if end <= start:
            continue
        level = min(1., np.mean(energy[a:b]) / reference)
        strength = float(.36 + .52*np.sqrt(level))
        if a-last_end <= 7 and notes[-1]["key"] == path[a]:
            notes[-1]["len"] = end - notes[-1]["at"]
            notes[-1]["strength"] = max(notes[-1]["strength"], strength)
        else:
            notes.append(dict(at=start, len=end-start, key=int(path[a]),
                              strength=strength, patch=None))
        last_end = b
    return notes
