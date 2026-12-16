"""Compare FluidR3 GM in FluidSynth and AMI with identical notes and effect bypasses."""
import argparse
import ctypes as C
import ctypes.util
import os
from pathlib import Path
import struct
import subprocess

import numpy as np


def binding(name, result, *args):
    function = getattr(fluid, name)
    function.restype = result
    function.argtypes = args
    return function


def bypass_bank(source, destination, case):
    # Zero only the target operator. Keep bag indices and default-route overrides intact.
    data = bytearray(source.read_bytes())
    table = b'imod' if case == 'mod' else b'igen'
    pos = data.index(table, data.rindex(b'pdta'))
    size, = struct.unpack_from('<I', data, pos + 4)
    for i in range(pos + 8, pos + 8 + size, 10 if case == 'mod' else 4):
        if case == 'mod' or struct.unpack_from('<H', data, i)[0] == 57:
            struct.pack_into('<h', data, i + (4 if case == 'mod' else 2), 0)
    destination.write_bytes(data)


def reference(path, case, enabled):
    settings = new_settings()
    for effect in ('chorus', 'reverb'):
        set_int(settings, f'synth.{effect}.active'.encode(), int(case == effect and enabled))
    set_num(settings, b'synth.sample-rate', 44100.)
    synth = new_synth(settings)
    try:
        bank = load(synth, os.fsencode(path), 1)
        assert bank >= 0
        program, key, vel = {'mod': (61, 36, 36), 'choke': (0, 46, 100)}.get(case, (4, 60, 96))
        assert select(synth, 0, bank, 128 if case == 'choke' else 0, program) == 0
        cc(synth, 0, 91, 0)
        cc(synth, 0, 93, 0)
        on(synth, 0, key, vel)
        audio = np.zeros((81920, 2), np.float32)
        for start, stop in [(0, 16384), (16384, len(audio))]:
            if start:
                if case == 'choke':
                    on(synth, 0, 42, 51)
                else:
                    off(synth, 0, key)
            ptr = audio[start:].ctypes.data
            assert render(synth, stop-start, ptr, 0, 2, ptr, 1, 2) == 0
        return audio
    finally:
        free_synth(synth)
        free_settings(settings)


def rms(x):
    return np.sqrt(np.mean(np.square(x.astype(np.float64))))


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('bank', type=Path)
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    subprocess.run(['cargo', 'test', '--offline', '--bin', 'amigo-musician',
                    'render_effects_reference', '--', '--ignored'], check=True,
                   env=dict(os.environ, AMIGO_SOUNDFONT=str(args.bank.resolve()),
                            AMIGO_COMPARE_DIR=str(args.output.resolve())))
    fluid = C.CDLL(ctypes.util.find_library('fluidsynth'))
    P, I, S = C.c_void_p, C.c_int, C.c_char_p
    new_settings = binding('new_fluid_settings', P)
    set_int = binding('fluid_settings_setint', I, P, S, I)
    set_num = binding('fluid_settings_setnum', I, P, S, C.c_double)
    new_synth = binding('new_fluid_synth', P, P)
    load = binding('fluid_synth_sfload', I, P, S, I)
    select = binding('fluid_synth_program_select', I, P, I, I, I, I)
    on = binding('fluid_synth_noteon', I, P, I, I, I)
    off = binding('fluid_synth_noteoff', I, P, I, I)
    cc = binding('fluid_synth_cc', I, P, I, I, I)
    render = binding('fluid_synth_write_float', I, P, I, P, I, I, P, I, I)
    free_synth = binding('delete_fluid_synth', None, P)
    free_settings = binding('delete_fluid_settings', None, P)
    import tempfile
    with tempfile.TemporaryDirectory() as tmp:
        for case in ('mod', 'chorus', 'reverb', 'choke'):
            alt = Path(tmp) / 'bypass.sf2'
            if case in ('mod', 'choke'):
                bypass_bank(args.bank, alt, case)
            for engine in ('fluid', 'amigo'):
                pair = []
                for enabled in (True, False):
                    name = args.output / f'{case}-{engine}-{str(enabled).lower()}.pcm'
                    if engine == 'fluid':
                        path = alt if not enabled and case in ('mod', 'choke') else args.bank
                        reference(path, case, enabled).tofile(name)
                    pair.append(np.fromfile(name, dtype='<f4').reshape(-1, 2))
                a, b = pair
                assert np.isfinite(a).all() and rms(b[:16384]) > 0
                region = slice(24576, 32768) if case == 'choke' else slice(0, 65536)
                delta = rms((a-b)[region]) / rms(b[:16384])
                ratio = 20*np.log10(rms(a[region])/rms(b[region]))
                print(f'{case:8} {engine:5} effect_delta/dry_attack={delta:.5f} enabled/bypass={ratio:+.2f} dB')
                if case == 'mod':
                    def centroid(clip):
                        mono = clip[2048:14336].mean(axis=1)
                        power = abs(np.fft.rfft(mono * np.hanning(len(mono))))**2
                        freq = np.fft.rfftfreq(len(mono), 1/44100)
                        return np.dot(freq, power) / power.sum()
                    muted, active = centroid(b), centroid(a)
                    print(f'  spectral centroid {muted:.2f} -> {active:.2f} Hz')
                    assert active < muted
                assert delta > 1e-5 and (case != 'choke' or ratio < -3)
    # Audition original/AMI pairs in test order, with both dry attacks at the same RMS.
    import wave
    with wave.open(str(args.output / 'original-vs-ami.wav'), 'wb') as out:
        out.setparams((2, 2, 44100, 0, 'NONE', 'not compressed'))
        for case in ('mod', 'chorus', 'reverb', 'choke'):
            for engine in ('fluid', 'amigo'):
                load_pcm = lambda flag: np.fromfile(
                    args.output / f'{case}-{engine}-{flag}.pcm', dtype='<f4').reshape(-1, 2)
                clip = load_pcm('true') * (0.04 / rms(load_pcm('false')[:16384]))
                out.writeframes((np.clip(clip, -1, 1)*32767).astype('<i2').tobytes())
                out.writeframes(bytes(4410*4))
