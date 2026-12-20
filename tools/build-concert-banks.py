"""Build performance AMIs from the expressive orchestra or the native FluidR3 catalog.
Python 3.14+, NumPy and FFmpeg. See docs/concert-banks.md for the build commands.
"""
import argparse
from collections import defaultdict
from concurrent.futures import ThreadPoolExecutor
from contextlib import ExitStack
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import struct
import subprocess
from tempfile import TemporaryDirectory
from zipfile import ZIP_STORED, ZIP_ZSTANDARD, ZipFile

import numpy as np
from violin_sustain import steady_violin


def chunks(data):
    at = 0
    while at < len(data):
        kind, size = struct.unpack_from("<4sI", data, at)
        yield kind, data[at+8:at+8+size]
        at += 8 + size + (size & 1)


def soundfont_hashes(path):
    lists = {bytes(v[:4]): dict(chunks(v[4:])) for k, v in
             chunks(memoryview(path.read_bytes())[12:]) if k == b'LIST'}
    pcm = lists[b'sdta'][b'smpl']
    headers = lists[b'pdta'][b'shdr']
    hashes = defaultdict(set)
    for name, start, end, *_ in struct.iter_unpack('<20sIIIIIBbHH', headers[:-46]):
        hashes[name.split(b'\0')[0].decode('latin1').strip()].add(sha256(pcm[2*start:2*end]).digest())
    return hashes


def compact_flac(raw):
    # The archive already carries credits and sample metadata. Preserve STREAMINFO
    # and encoded frames; encoder tags, seek tables and padding serve no purpose here.
    if not raw.startswith(b'fLaC') or raw[4] & 127 or raw[5:8] != b'\0\0\x22':
        raise ValueError('invalid FLAC stream')
    pos = 4
    while True:
        last = raw[pos] & 128
        pos += 4 + int.from_bytes(raw[pos+1:pos+4], 'big')
        if last:
            return b'fLaC\x80' + raw[5:42] + raw[pos:]


def ffmpeg(args, data):
    return subprocess.run(['ffmpeg', '-hide_banner', '-v', 'error', '-threads', '1', *args],
                          input=data, stdout=subprocess.PIPE, check=True).stdout


def route(source, destination, amount, secondary=0):
    return dict(source=source, secondary=secondary, destination=destination, amount=amount, transform=0)


def setup_root(root, orchestra):
    if orchestra:
        # Retain the authored Tone wheel vibrato and give the room a modest send.
        root['soundfont'] = dict(chorus=0, reverb={'Wind':95, 'Strings':85, 'Keys':65, 'Drums':55}[root['family']],
            exclusive_class=0, routes=[
                route(1282, 48, 270), route(1415, 48, 960), route(1419, 48, 960),
                route(650, 17, 500), route(526, 52, 12700, 16),
                route(219, 16, 350), route(221, 15, 250), route(13, 8, 240)])
    # Put the two typing-keyboard rows near the middle of the first articulation.
    zones = [r for r in root['regions'] if r.get('technique',0)==0]
    keys = sorted({k for r in zones for k in range(r['keys'][0], r['keys'][1]+1)})
    if keys and 'keyboard_q_octave' not in root:
        root['keyboard_q_octave'] = min(range(2,9), key=lambda n: (
            -sum(12*n <= k <= 12*n+28 for k in keys),abs(12*n+14-np.median(keys)), abs(n-4)))


def short_voice(v, x, rate, bass):
    start, _, _, end = v['points']
    window = x[start:end]
    for cycles in ([24,12,6,3,2] if bass else [6,4,3,2]):
        candidate = steady_violin(v | dict(mode='Loop',points=[0,0,len(window),len(window)]),
                                  window,rate,cycles=cycles)
        if candidate.get('crossfade') and candidate['points'][1] > 0:
            a,b=candidate['points'][1:3]
            if np.max(np.abs(window[a:b].astype(np.float64))) == 0:
                continue
            candidate.update(points=[start,start+a,start+b,start+b],fade_on_release=True)
            if candidate.get('tone'):
                candidate['tone']=candidate['tone'] | dict(sustain=max(.42,candidate['tone']['sustain']))
            return candidate
    raise ValueError('no audible pitch-matched loop: '+v['name'])


def build(args, stack):
    source=stack.enter_context(ZipFile(args.bank))
    manifest=json.loads(source.read('instruments.json'))
    patches, roots, metas=(manifest[k] for k in ('patches','roots','samples'))
    orchestra=args.downloads is not None
    wave_sources={}
    if orchestra:
        for filename in ('VSCO-2-CE-1.1.0.zip','VCSL-1.2.2-RC.zip','Karoryfer_Bigcat_cello.v1.001.zip'):
            archive=stack.enter_context(ZipFile(args.downloads/filename))
            wave_sources.update({n:archive for n in archive.namelist() if n.lower().endswith('.wav')})
    else:
        hashes=soundfont_hashes(args.sf2)

    plans=[]
    needed=defaultdict(set)
    for i in roots.copy():
        root=patches[i]
        setup_root(root,orchestra)
        ethnic = re.search(r'\[\d+:(104|105|106|107)\]$',root['name'])
        if (root['family']!='Strings' and not ethnic) or root['name'].endswith('안정된 아르코'):
            continue
        targets={r['target'] for r in root['regions'] if r.get('trigger','Attack')=='Attack'
                 and patches[r['target']]['mode']!='Loop'}
        if targets:
            plans.append((i,targets))
            for t in targets:
                needed[patches[t]['sample']].add(t)
    def encode(i):
        meta=metas[i]
        fmt='s16le' if meta['format']=='I16' else 's24le'
        options=['-f',fmt,'-ac',str(meta['channels']),'-ar',str(meta['rate'])]
        owner=meta.get('pcm_ref', i)
        original=compact_flac(source.read(f'samples/{owner}.flac'))
        if orchestra:
            wav=wave_sources[meta['source']].read(meta['source'])
            fields=dict(chunks(wav[12:]))
            pcm=fields[b'data']
            codec,ch,rate,_,_,bits=struct.unpack_from('<HHIIHH',fields[b'fmt '])
            if (codec,ch,rate,bits)!=(1,meta['channels'],meta['rate'],16 if fmt=='s16le' else 24):
                raise ValueError(meta['source'])
        else:
            pcm=ffmpeg(['-i','pipe:0','-f',fmt,'pipe:1'],original)
            if sha256(pcm).digest() not in hashes[meta['source']]:
                raise ValueError('SF2 PCM mismatch: '+meta['source'])
        alternate=compact_flac(ffmpeg([*options,'-i','pipe:0','-c:a','flac','-threads','1',
                  '-compression_level','8' if orchestra else '12','-f','flac','pipe:1'],pcm))
        payload=min([original,alternate],key=len)
        if ffmpeg(['-i','pipe:0','-f',fmt,'pipe:1'],payload)!=pcm:
            raise ValueError('FLAC round-trip mismatch: '+meta['source'])
        variants={}
        if needed[i]:
            if fmt=='s16le':
                x=np.frombuffer(pcm,'<i2')
            else:
                octets=np.frombuffer(pcm,np.uint8).reshape(-1,3).astype(np.int32)
                x=(octets[:,0] | octets[:,1]<<8 | octets[:,2]<<16)<<8>>8
            x=x.reshape(-1,meta['channels'])
            for target in needed[i]:
                variants[target]=short_voice(patches[target],x,meta['rate'],'Contrabass' in meta['source'])
        return payload,sha256(pcm).digest(),variants,len(pcm)

    remap={}; shared={}; kept=[]; copies={}; raw_bytes=0
    with ZipFile(args.output,'x') as out:
        with ThreadPoolExecutor(max_workers=6) as pool:
            for i,(payload,digest,variants,nbytes) in enumerate(pool.map(encode, range(len(metas)), buffersize=12)):
                key=(digest,metas[i]['rate'],metas[i]['channels'],metas[i]['format'])
                if key not in shared:
                    shared[key]=len(kept)
                    out.writestr(f'samples/{len(kept)}.flac',payload,ZIP_STORED)
                    kept.append({k:v for k,v in metas[i].items() if k != "pcm_ref"});raw_bytes+=nbytes
                remap[i]=shared[key]
                for t,v in variants.items():
                    copies[t]=len(patches);patches.append(v)
                if (i+1)%250==0: print(f'{i+1}/{len(metas)} samples verified',flush=True)
        for i,targets in plans:
            root=patches[i]
            regions=[r | dict(target=copies[r['target']]) if r['target'] in targets else r for r in root['regions']]
            roots.append(len(patches))
            patches.append(root | dict(name=root['name']+' · 짧은 반복',regions=regions))
            print('loop:', root['name'],len(targets))
        for patch in patches:
            patch['sample']=remap[patch['sample']]
        manifest['samples']=kept
        out.writestr('instruments.json',json.dumps(manifest,ensure_ascii=False,separators=(',',':')),
                     ZIP_ZSTANDARD,compresslevel=19)
        credits=source if orchestra else stack.enter_context(ZipFile(args.credits))
        for name in credits.namelist():
            if name.startswith('credits/'):
                out.writestr(name,credits.read(name),ZIP_ZSTANDARD)
    print(f'{len(roots)} instruments, {len(plans)} duplicates, {len(kept)} FLAC, {raw_bytes} PCM bytes, {args.output.stat().st_size} AMI bytes')


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('bank',type=Path)
    parser.add_argument('output',type=Path)
    group=parser.add_mutually_exclusive_group(required=True)
    group.add_argument('--downloads',type=Path)
    group.add_argument('--sf2',type=Path)
    parser.add_argument('--credits',type=Path)
    args=parser.parse_args()
    if args.sf2 and not args.credits:
        parser.error('FluidR3 requires its original credits AMI')
    final=args.output
    if final.exists():parser.error('choose a new output file')
    with TemporaryDirectory(dir=final.parent) as scratch, ExitStack() as stack:
        args.output=Path(scratch)/final.name
        build(args,stack)
        os.link(args.output, final)
