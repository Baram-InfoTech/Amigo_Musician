"""Select a short, crossfaded sustain loop at the recorded root pitch."""
import numpy as np


def steady_violin(voice, waveform, rate, *, cycles=6):
    """Keep the bow attack, then loop a phase-matched, pitch-locked sustain."""
    if voice["mode"] != "Loop":
        return voice
    period = rate / (440 * 2 ** ((voice["root"]-69)/12))
    cycle = round(cycles*period)
    fade = max(2, round(period))
    end = voice["points"][2]
    high = min(end-cycle-fade-1, round(.95*rate))
    low = min(round(.45*rate), high//2)
    if high <= low or cycle <= fade:
        return voice
    x = waveform[:high+cycle+fade].astype(np.float64)
    # Compare the two splice windows after a fixed number of musical cycles.
    costs = (x[cycle:] - x[:-cycle])**2
    power = x[cycle:]**2 + x[:-cycle]**2
    if x.ndim == 2:
        costs = costs.sum(axis=1)
        power = power.sum(axis=1)
    def windows(v):
        sums = np.r_[0., np.cumsum(v)]
        return sums[low+fade:high+fade] - sums[low:high]
    energy = windows(power)
    error = windows(costs) / np.maximum(energy, np.finfo(float).tiny)
    error[energy < .15*energy.max()] = np.inf
    start = low + int(np.argmin(error))
    stop = start + cycle + fade
    return voice | dict(points=[0,start,stop,stop],crossfade=fade)


def add_natural_section(patches, section, frames):
    """Keep the section slot for natural arco and share its PCM with a steady section."""
    steady = patches[section]
    if steady["techniques"][0] != "안정된 아르코":
        raise ValueError("Expected the steady arco section")
    stable_slot = len(patches)
    patches.append(steady | {"name": "바이올린 섹션 · 안정된 아르코"})

    def natural(voice):
        end = frames[voice["sample"]]
        return voice | dict(mode="Gate", points=[0, 0, end, end], crossfade=0)

    regions = []
    targets = {}
    for region in steady["regions"]:
        if region["technique"] == 0:
            target = region["target"]
            if target not in targets:
                targets[target] = len(patches)
                patches.append(natural(patches[target]))
            region = region | {"target": targets[target]}
        regions.append(region)
    patches[section] = natural(steady) | {
        "name": "바이올린 섹션 · 자연 아르코",
        "techniques": ["자연 아르코", *steady["techniques"][1:]],
        "regions": regions,
    }
    return stable_slot
