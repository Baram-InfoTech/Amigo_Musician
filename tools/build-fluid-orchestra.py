"""Build a native AMI from the published FluidR3 GM bank and revoice the Beethoven AMM."""
import argparse
from functools import cache
import hashlib
import mmap
import tempfile
from contextlib import contextmanager
import json
from pathlib import Path
import struct
import subprocess
from zipfile import ZipFile, ZIP_STORED, ZIP_ZSTANDARD

import numpy as np

from chamber_song import write_song
from violin_sustain import steady_violin


def chunks(data):
    pos = 0
    while pos < len(data):
        tag, size = struct.unpack_from("<4sI", data, pos)
        if pos + 8 + size > len(data):
            raise ValueError("Truncated RIFF chunk")
        yield tag, data[pos+8:pos+8+size]
        pos += 8 + size + size % 2


def label(raw):
    return raw.split(b"\0")[0].decode("latin-1").strip()


def zones(start, end, bags, generators, selector):
    common = {}
    for i in range(start, end):
        local = dict(generators[bags[i][0]:bags[i+1][0]])
        if selector in local:
            yield common | local
        elif i == start:
            common = local


def bounds(p, z, op):
    left, right = p.get(op, 0x7f00), z.get(op, 0x7f00)
    return max(left & 255, right & 255), min(left >> 8, right >> 8)


def seconds(timecents):
    return 0 if timecents <= -32768 else min(60., 2 ** (timecents / 1200))


def family(bank, gm):
    if bank == 128 or gm in (47, 112, 113, 114, 115, 116, 117, 118, 119):
        return "Drums"
    if 24 <= gm <= 51:
        return "Strings"
    if 56 <= gm <= 79:
        return "Wind"
    return "Keys"


# Root order corresponds to the original 18 orchestral desks. The cello retains
# the score's three technique indices, including a shortened bowed articulation.
DESKS = [(48,45), (41,45), (42,42,45), (43,45), (73,), (68,), (71,), (70,),
         (60,), (56,), (57,), (58,), (46,), (6,), (47,), (9,), (11,), (48,)]


@contextmanager
def output_file(path):
    # Publish a complete archive only after its central directory has been written.
    with tempfile.TemporaryDirectory(dir=path.parent) as directory:
        temporary = Path(directory) / path.name
        yield temporary
        temporary.replace(path)


def build(sf2, credits, output, *, catalog=False, selected=None):
    with sf2.open("rb") as file:
        mapped = mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ)
    if not catalog and hashlib.sha256(mapped).hexdigest() != (
        "74594e8f4250680adf590507a306655a299935343583256f3b722c48a1bc1cb0"
    ):
        raise ValueError("The Beethoven profile is calibrated for FluidR3 GM 3.1")
    # Views of the mapped tables keep it alive through conversion and in tracebacks.
    convert(memoryview(mapped), credits, output, catalog, selected)
    mapped.close()


def convert(data, credits, output, catalog, selected):
    if bytes(data[:4]) != b"RIFF" or bytes(data[8:12]) != b"sfbk":
        raise ValueError("Expected an SF2 RIFF bank")
    lists = {bytes(v[:4]): dict(chunks(v[4:])) for k,v in chunks(data[12:]) if k == b"LIST"}
    def table(name, fmt):
        return list(struct.iter_unpack("<"+fmt, lists[b"pdta"][name.encode()]))
    ph, ih = table("phdr","20sHHHIII"), table("inst","20sH")
    pb, ib = table("pbag","HH"), table("ibag","HH")
    pg, ig = table("pgen","Hh"), table("igen","Hh")
    headers = table("shdr","20sIIIIIBbHH")
    pcm = np.frombuffer(lists[b"sdta"][b"smpl"], "<i2")
    patches, samples, presets, roots = [], [], {}, []
    sample_headers = []
    total = 0
    with ZipFile(output, "w", ZIP_ZSTANDARD, compresslevel=9) as out:
        @cache
        def sample(index, rate, pan):
            nonlocal total
            name, start, end, *_ = headers[index]
            mono = pcm[start:end]
            if not len(mono):
                raise ValueError(f"Empty sample {index}")
            channels = 1
            audio = mono
            if pan:
                angle = (500+pan)*np.pi/2000
                audio = np.rint(mono[:,None]*[np.cos(angle), np.sin(angle)]).astype("<i2")
                channels = 2
            total += audio.nbytes
            flac = subprocess.run(
                ["sox", "-D", "-t", "raw", "-L", "-e", "signed-integer", "-b", "16",
                 "-r", str(rate), "-c", str(channels), "-", "-t", "flac", "-C", "8", "-"],
                input=audio.tobytes(), stdout=subprocess.PIPE, check=True,
            ).stdout
            idx = len(samples)
            out.writestr(f"samples/{idx}.flac", flac, ZIP_STORED)
            sample_headers.append(index)
            samples.append(dict(rate=rate, channels=channels, format="I16", codec="flac",
                                frames=len(mono), source=label(name)))
            return idx

        for i, (raw, gm, bank, start, *_) in enumerate(ph[:-1]):
            if selected and (bank,gm) not in selected:
                continue
            fam = family(bank,gm)
            regions = []
            for preset in zones(start, ph[i+1][3], pb, pg, 41):
                inst = preset[41]
                for zone in zones(ih[inst][1], ih[inst+1][1], ib, ig, 53):
                    low, high = bounds(preset,zone,43)
                    quiet, loud = bounds(preset,zone,44)
                    if low > high or quiet > loud:
                        continue
                    def gen(op, default=0):
                        return preset.get(op,0) + zone.get(op,default)
                    index = zone[53]
                    name, begin, end, a, b, rate, pitch, correction, _, _ = headers[index]
                    frames = end - begin
                    root = zone.get(58, pitch if pitch <=127 else 60)
                    # For nonstandard key scaling approximate the zone at its middle key.
                    cents = gen(51)*100 + gen(52) + correction + (gen(56,100)-100)*((low+high)/2-root)
                    tuned_root = max(0,min(127,root-round(cents/100)))
                    hz = round(rate * 2**((cents+(tuned_root-root)*100)/1200))
                    idx = sample(index,hz,max(-500,min(500,gen(17))))
                    a += gen(2)+32768*gen(45)-begin
                    b += gen(3)+32768*gen(50)-begin
                    looping = zone.get(54,0)&1 and 0<=a<b<=frames
                    # Keep held notes looping while the AMI release envelope fades.
                    points = [0,a,b,b] if looping else [0,0,frames,frames]
                    tone = dict(hold=seconds(gen(35,-12000)),decay=seconds(gen(36,-12000)),
                                sustain=min(1.,10**(-gen(37)/200)),delay=seconds(gen(33,-12000)),
                                cutoff_hz=min(20000.,max(20.,8.176*2**(gen(8,13500)/1200))),
                                brightness_octaves=.7, vibrato_cents=0)
                    target = len(patches)
                    patches.append(dict(name=label(name), family=fam, sample=idx, root=tuned_root,
                                        auxiliary=True, points=points, mode="Loop" if looping else "Gate",
                                        gain=1., tone=tone, attack=seconds(gen(34,-12000)),
                                        release=max(.012,seconds(gen(38,-12000))), fade_on_release=True))
                    hi = np.float32((loud+.5)/127)
                    strength = [float(np.float32(max(0,(quiet-.5)/127))),
                                1. if loud==127 else float(np.nextafter(hi,np.float32(0)))]
                    regions.append(dict(keys=[low,high],strength=strength,technique=0,trigger="Attack",
                                        sequence=[1,1],target=target,gain=10**(-max(0,gen(48))/200)))
            if not regions:
                raise ValueError(f"Empty preset {bank}:{gm}")
            root = patches[regions[0]["target"]].copy()
            for key in ("tone","fade_on_release"):
                root.pop(key)
            presets[bank,gm] = len(patches)
            roots.append(len(patches))
            patches.append(root | dict(name=f"{label(raw)} [{bank}:{gm}]", auxiliary=False,
                                       regions=regions,techniques=["기본"],switches={}))
        desks = []
        if not roots or selected and selected.difference(presets):
            raise ValueError(f"Missing presets: {selected.difference(presets) if selected else 'all'}")
        for desk, programs in enumerate(() if catalog else DESKS):
            bank = 128 if desk == 17 else 0
            base = patches[presets[bank,programs[0]]]
            regions = []
            for technique, gm in enumerate(programs):
                for r in patches[presets[bank,gm]]["regions"]:
                    target = r["target"]
                    if desk == 0 and technique == 0:
                        voice = patches[target]
                        idx = voice["sample"]
                        _, begin, end, *_ = headers[sample_headers[idx]]
                        target = len(patches)
                        patches.append(steady_violin(voice,pcm[begin:end],samples[idx]["rate"]))
                    if desk == 2 and technique == 1:
                        target = len(patches)
                        patches.append(patches[r["target"]] | dict(mode="Gate",release=.06,
                            tone=patches[r["target"]]["tone"] | dict(hold=.03,decay=.14,sustain=0)))
                    regions.append(r | dict(technique=technique,target=target))
            labels = ["아르코","스타카토","피치카토"] if desk==2 else (
                ["아르코","피치카토"] if len(programs)==2 else ["기본"])
            desks.append(len(patches))
            patches.append(base | dict(name=("Orchestra · Violin (steady bow)" if desk==0 else "Orchestra · "+base["name"]),regions=regions,techniques=labels,
                switches={str(12+i):i for i in range(len(labels))} if len(labels)>1 else {}))
        if catalog:
            notices = [credits / name for name in ("copyright", "README")] if credits.is_dir() else [credits]
            for notice in notices:
                out.writestr(f"credits/source/{notice.name}", notice.read_bytes())
            for tag in (b"INAM", b"IENG", b"ICOP", b"ICMT"):
                value = lists.get(b"INFO", {}).get(tag)
                if value:
                    out.writestr("credits/source/"+tag.decode()+".txt", bytes(value).rstrip(b"\0"))
        else:
            for name in ("copyright", "README"):
                out.writestr("credits/FluidR3/"+name, (credits/name).read_bytes())
        out.writestr("instruments.json",json.dumps(dict(version=1, roots=desks+roots, patches=patches,
            samples=samples), ensure_ascii=False,separators=(",",":")))
        print(f"{len(roots)} presets + {len(desks)} orchestral instruments; {len(samples)} samples; {total:,} PCM bytes")


# Measured on the same score at the original channel faders, averaging the
# median and 90th-percentile differences of sampled note-on RMS levels (dB).
# The two violin desks share one instrument trim.
BEETHOVEN_TRIMS = (-14.8,-4.8,-.25,-.75,-2.7,-4.85,-9.55,3.15,-2.75,
                   -9.9,-16.15,-27.25,-.4,-14.6,2.75,-19.85,21.7,2.9)


def revoice(source, bank, output):
    with ZipFile(source) as z:
        song = json.loads(z.read("song.json"))
    def replace(collection):
        tracks = song["tracks"]
        if len(tracks)!=19:
            raise ValueError("Expected the 19-track Beethoven arrangement")
        for patch_id, trim in zip(collection["roots"][:18], BEETHOVEN_TRIMS, strict=True):
            for region in collection["patches"][patch_id]["regions"]:
                region["gain"] *= 10 ** (trim / 20)
        for i,t in enumerate(tracks):
            t["patch"] = collection["roots"][max(0,i-1)]
            t["name"] = t["name"].removesuffix(" · Bigcat")
            if any(n.get("patch") is not None for n in t["notes"]):
                raise ValueError("Unexpected per-note patch override")
        return tracks,song["controls"],song["title"]+" · FluidR3",song["bpm"],song["details"] | {"soundfont":"FluidR3 GM"}
    write_song(bank,output,replace)
    # Retain the copyright files for the score/arrangement too, if present.
    with ZipFile(source) as original, ZipFile(output,"a",ZIP_ZSTANDARD) as new:
        for name in original.namelist():
            if name.startswith("credits/") and not any(s in name for s in ("VSCO","VCSL","Bigcat")) and name not in new.namelist():
                new.writestr(name,original.read(name))


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--catalog", action="store_true", help="Convert presets without Beethoven adaptations")
    parser.add_argument("--preset", action="append", default=[], metavar="BANK:PROGRAM")
    for arg in ("sf2","credits","output_bank"):
        parser.add_argument(arg,type=Path)
    for arg in ("source_song","output_song"):
        parser.add_argument(arg,type=Path,nargs="?")
    args=parser.parse_args()
    if args.catalog and (args.source_song or args.output_song) or not args.catalog and (
        not args.source_song or not args.output_song or args.preset):
        parser.error("Catalog mode accepts presets. Beethoven mode requires source and output songs.")
    paths=[p.resolve() for p in (args.sf2,args.credits,args.output_bank,args.source_song,args.output_song) if p]
    if len(paths)!=len(set(paths)):
        parser.error("Use distinct input and output paths")
    selected = {tuple(map(int,p.split(":"))) for p in args.preset}
    with output_file(args.output_bank) as out:
        build(args.sf2,args.credits,out,catalog=args.catalog,selected=selected)
    if args.output_song:
        with output_file(args.output_song) as out:
            revoice(args.source_song,args.output_bank,out)
