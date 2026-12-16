"""두 곡의 신스를 합성하고, 선별한 FluidR3 음원과 함께 FLAC 패치로 준비한다."""
from io import BytesIO
from pathlib import Path
import subprocess
import wave
from zipfile import ZipFile

import numpy as np

ROOT = Path(__file__).resolve().parents[2]
RATE = 32000
TAU = 2 * np.pi


def synth(voice, root, duration):
    t = np.arange(round(RATE * duration)) / RATE
    phase = 440 * 2 ** ((root - 69) / 12) * t
    def sine(cycles):
        return np.sin(TAU * cycles)

    def layer(detune):
        p = phase * detune
        if voice == "rail":
            return (sine(p) + .37 * sine(2*p + .07*sine(3*p)) +
                    .62*np.exp(-10*t)*sine(3*p) + .21*np.exp(-5*t)*sine(5*p)) * (.67+.33*np.exp(-9*t))
        if voice == "glass":
            return sine(p + (.06+.35*np.exp(-9*t))*sine(2*p)) * (.26+.74*np.exp(-2.7*t))
        if voice == "ribbon":
            v = p + .055 * sine(4.7*t) * np.minimum(3*t, 1)
            return sum(sine(k*v) * np.exp(-k*(.20-.09*np.exp(-4*t))) / k for k in range(1,12))
        if voice == "ion":
            return sine(p + (.085+.20*np.exp(-7*t))*sine(p)) + .20*sine(2*p)
        if voice == "prism":
            return (sine(p) + .33*sine(2*p) + .18*sine(4*p + .09*sine(1.5*p))) * (.55+.45*np.exp(-4*t))
        if voice == "cloud":
            return sum(sine(k*p + .055*sine(.34*t+k/8)) / k**1.45 for k in (1,2,3,5,7))
        if voice == "beacon":
            return sine(p + (.12+.20*np.exp(-6*t))*sine(3*p)) + .18*sine(p*2.002)
        raise ValueError(voice)

    spread = {"glass": .0009, "ribbon": .0018, "prism": .0022, "cloud": .0029, "beacon": .0008}.get(voice, 0)
    center = layer(1)
    stereo = np.column_stack([.58*center + .42*layer(1+sign*spread) for sign in (-1,1)])
    if voice == "cloud":
        stereo *= np.minimum(1, t/.24)[:,None] * (.88 + .12*sine(.44*t)[:,None])
    # 실제 샘플의 양 끝도 무음에 닿도록 하여 음역 밖으로 조율해도 클릭이 생기지 않는다.
    stereo *= (np.minimum(1, t/.003)*np.minimum(1,(duration-t)/.08))[:,None]
    return stereo


def factory_pcm(archive, asset):
    with wave.open(BytesIO(archive.read(asset+".wav"))) as w:
        rate = w.getframerate()
        data = np.frombuffer(w.readframes(w.getnframes()), dtype="<i2").astype(float) / 32768
    # 내장 드럼 렌더 뒤의 무음을 잘라 패드와 손가락 드럼으로도 바로 쓸 수 있게 한다.
    active = np.flatnonzero(abs(data) > max(abs(data))*.0012)
    end = min(len(data), active[-1] + rate//50)
    data = data[:end].copy()
    fade = min(rate//100, end)
    data[-fade:] *= np.linspace(1,0,fade)
    return rate, data[:,None]


def instrument_bank():
    bank = {}
    def add(ident, name, family, root, rate, data, attack, release, source, percussion=False):
        pcm = np.rint(data * (26000 / np.abs(data).max())).astype("<i2")
        encoded = subprocess.run(["ffmpeg","-nostdin","-v","error","-f","s16le","-ar",str(rate),
                                  "-ac",str(pcm.shape[1]),"-i","pipe:0","-c:a","flac",
                                  "-compression_level","8","-f","flac","pipe:1"],
                                 input=pcm.tobytes(), capture_output=True, check=True).stdout
        sample = dict(rate=rate, channels=pcm.shape[1], format="I16", frames=len(pcm),
                      codec="flac", source=source)
        patch = dict(name=name, family=family, root=root, mode="OneShot" if percussion else "Gate",
                     points=[0,0,len(pcm),len(pcm)], gain=1., attack=attack, release=release)
        bank[ident] = (sample, patch, encoded)

    for ident,name,family,root,duration,attack,release in (
        ("rail","톱니 레일 베이스","Keys",40,2.4,.003,.052),
        ("glass","유리 펄스","Keys",72,2.5,.002,.115),
        ("ribbon","리본 리드","Keys",69,3.8,.015,.17),
        ("cloud","편광 패드","Keys",62,5.2,.055,.48),
        ("ion","이온 서브 베이스","Keys",38,2.6,.004,.07),
        ("prism","프리즘 리드","Keys",72,3.5,.009,.23),
        ("beacon","비콘 벨","Keys",77,3.1,.003,.30),
    ):
        add(ident,name,family,root,RATE,synth(ident,root,duration),attack,release,"Original synthesis / "+ident)
    with ZipFile(ROOT/"assets/factory.zip") as factory:
        for ident,name,asset,key in (
            ("kick","킥","d36",36),("snare","스네어","d38",38),("clap","클랩","d39",39),
            ("hat","닫힌 하이햇","d42",42),("openhat","열린 하이햇","d46",46),
            ("tom","플로어 톰","d45",45),("crash","크래시","d49",49),
            ("guitar","클린 기타","p27",60),("organ","퍼커시브 오르간","p17",60),
        ):
            rate,data = factory_pcm(factory,asset)
            drum = asset.startswith("d")
            add(ident,name,"Drums" if drum else "Keys",key,rate,data,.001,.09,
                "FluidR3 GM / "+asset,drum)
    return bank
