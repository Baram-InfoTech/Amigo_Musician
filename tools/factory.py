"""Build portable audition samples from the MIT-licensed FluidR3 GM bank."""
import ctypes as c
from io import BytesIO
from pathlib import Path
import json
import sys
import wave
import zipfile

ROOT = Path(__file__).resolve().parents[1]
rate = 22050
lib = c.CDLL("libfluidsynth.so.3")
def bind(name, result, *args):
    fn = getattr(lib, name)
    fn.restype, fn.argtypes = result, args
    return fn
p, i, s = c.c_void_p, c.c_int, c.c_char_p
settings = bind("new_fluid_settings", p)()
bind("fluid_settings_setnum", i, p, s, c.c_double)(settings, b"synth.sample-rate", rate)
for fx in (b"synth.reverb.active", b"synth.chorus.active"):
    bind("fluid_settings_setint", i, p, s, i)(settings, fx, 0)
synth = bind("new_fluid_synth", p, p)(settings)
sf = bind("fluid_synth_sfload", i, p, s, i)(synth, str(Path(sys.argv[1])).encode(), 1)
assert sf >= 0
choose = bind("fluid_synth_program_select", i, p, i, i, i, i)
start = bind("fluid_synth_noteon", i, p, i, i, i)
mute = bind("fluid_synth_all_sounds_off", i, p, i)
render = bind("fluid_synth_write_s16", i, p, i, p, i, i, p, i, i)
presets = [(0, program, 60, f'p{program}') for program in range(128)]
presets += [(128, 0, key, f'd{key}') for key in range(35, 82)]
with zipfile.ZipFile(ROOT/'assets/factory.zip', 'w', zipfile.ZIP_DEFLATED) as pack:
    for bank, program, key, name in presets:
        mute(synth, 0)
        choose(synth, 0, sf, bank, program)
        start(synth, 0, key, 100)
        frames = int(rate * (1.8 if bank == 0 else 1.1))
        left, right = (c.c_int16 * frames)(), (c.c_int16 * frames)()
        render(synth, frames, left, 0, 1, right, 0, 1)
        data = BytesIO()
        with wave.open(data, 'wb') as w:
            w.setparams((1, 2, rate, frames, 'NONE', ''))
            w.writeframes(bytes(left))
        pack.writestr(name+'.wav', data.getvalue())
        if name in ('p0','p33','p73','d36','d38','d42','d45'):
            folder = ROOT/'android/assets/sounds'
            folder.mkdir(exist_ok=True)
            (folder/(name+'.wav')).write_bytes(data.getvalue())
