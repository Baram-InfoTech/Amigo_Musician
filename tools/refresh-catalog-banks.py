"""Author original and replacement concert catalogs. See docs/concert-banks.md."""
import argparse
from collections import Counter, defaultdict
from functools import lru_cache
from hashlib import sha256
import importlib.util
import json
import os
from pathlib import Path
import re
from tempfile import TemporaryDirectory
from zipfile import ZipFile, ZIP_STORED, ZIP_ZSTANDARD

import numpy as np

spec = importlib.util.spec_from_file_location("concert", Path(__file__).with_name("build-concert-banks.py"))
concert = importlib.util.module_from_spec(spec)
spec.loader.exec_module(concert)


def manifest(archive):
    return json.loads(archive.read("instruments.json"))


def default_voice():
    routes = [(1282,48,960,0), (1415,48,960,0), (1419,48,960,0), (650,17,500,0),
              (526,52,12700,16), (258,8,-2400,3330), (219,16,200,0), (221,15,200,0),
              (129,6,50,0), (13,6,50,0)]
    return dict(chorus=0, reverb=0, exclusive_class=0, routes=[concert.route(*r) for r in routes])


def donor_index(archive):
    bank = manifest(archive)
    index = defaultdict(list)
    for i in bank['roots']:
        root = bank['patches'][i]
        if root['name'].endswith(' · 짧은 반복'):
            continue
        for r in root['regions']:
            leaf = bank['patches'][r['target']]
            s = bank['samples'][leaf['sample']]
            key = (s['source'], s['frames'])
            # Legacy donor stereo panning, attenuation and static pitch scaling are baked in.
            sf = leaf['soundfont'].copy()
            sf['generators'] = [g for g in sf.get('generators', []) if g[0] not in (17, 48, 56)]
            index[key].append((root['name'].rsplit(' [', 1)[0], r, leaf['root'], sf))
    return index


def restore_replacement(bank, donors, catalog):
    patches = bank['patches']
    shared = {}
    variants = {}
    stats = Counter()
    standard = default_voice()
    for slot, idx in enumerate(bank['roots']):
        root = patches[idx]
        row = catalog[slot]
        if row['slot'] != slot:
            raise ValueError('replacement provenance slot mismatch')
        if not root['regions']:
            if root.get('keymap'):
                raise ValueError('unmapped direct keymap: '+root['name'])
            # A direct recording has no donor layers. Keep its authored envelope.
            root['soundfont'] = standard
            stats['standard'] += 1
        for r in root['regions']:
            target = r['target']
            leaf = patches[target]
            sample = bank['samples'][leaf['sample']]
            candidates = donors.get((sample['source'], sample['frames']), ())
            best = []
            score = None
            for name, zone, key, sf in candidates:
                # The replacement editor can trim a zone to fit a new overlay.
                if (zone['keys'][0] > r['keys'][0] or zone['keys'][1] < r['keys'][1]
                    or zone['strength'][0] > r['strength'][0]+1e-6
                    or zone['strength'][1] < r['strength'][1]-1e-6):
                    continue
                rank = (name == row['donor'], key == leaf['root'], zone['keys'] == r['keys'])
                if score is None or rank > score:
                    best, score = [sf], rank
                elif rank == score:
                    best.append(sf)
            if best and all(v == best[0] for v in best):
                voice = best[0]
                stats['matched'] += 1
            else:
                voice = standard
                stats['standard'] += 1
            token = json.dumps(voice, sort_keys=True, separators=(',', ':'))
            voice = shared.setdefault(token, voice)
            signature = (target, token)
            if signature not in variants:
                if 'soundfont' not in leaf:
                    leaf['soundfont'] = voice
                    variants[signature] = target
                else:
                    variants[signature] = len(patches)
                    patches.append(leaf | dict(soundfont=voice))
            r['target'] = variants[signature]
    return dict(stats)


def is_string(root):
    name, address = root['name'].rsplit(' [', 1)
    bank, program = map(int, address.rstrip(']').split(':'))
    if bank == 128 or name.startswith('GS ') and bank == 127 or program == 120:
        return False
    named = re.search(r'violin|viola|cello|strings?|pizzicato|fiddle|guitar|gtr|harp(?!si)|'
                      r'banjo|mandolin|sitar|koto|slap bass|contrabass|tremolo str', name, re.I)
    # MT/CM compatibility banks use their own program numbers.
    if bank in (126, 127):
        return bool(named)
    return bool(named or root['family'] == 'Strings' or program in (104, 105, 106, 107))


def make_loops(bank, archive):
    patches = bank['patches']
    changed, missed = {}, set()

    @lru_cache(maxsize=20)
    def waveform(i):
        owner = bank['samples'][i].get('pcm_ref', i)
        raw = archive.read(f'samples/{owner}.flac')
        pcm = concert.ffmpeg(['-i','pipe:0','-f','s32le','pipe:1'], raw)
        return np.frombuffer(pcm, '<i4').reshape(-1, bank['samples'][i]['channels'])

    @lru_cache(maxsize=None)
    def seam(sample, start, end, key):
        s = bank['samples'][sample]
        v = dict(name=s['source'], points=[start,start,end,end], root=key, mode='Gate')
        try:
            loop = concert.short_voice(v, waveform(sample), s['rate'], key < 40)
        except ValueError:
            return None
        return loop['points'], loop['crossfade']

    def looped_voice(voice):
        start, _, _, end = voice['points']
        found = seam(voice['sample'], start, end, voice['root'])
        if not found:
            return None
        points, fade = found
        result = voice | dict(mode='Loop', points=points, crossfade=fade, fade_on_release=True)
        if voice.get('tone'):
            result['tone'] = voice['tone'] | dict(sustain=max(.42, voice['tone'].get('sustain', 1)))
        return result

    additions = []
    direct_loops = 0
    for i in bank['roots'].copy():
        root = patches[i]
        if not is_string(root):
            continue
        regions = []
        modified = False
        if not root['regions'] and root['mode'] != 'Loop':
            copy = looped_voice(root)
            if copy:
                direct_loops += 1
                copy['name'] += ' · 짧은 반복'
                bank['roots'].append(len(patches))
                patches.append(copy)
                additions.append(root['name'])
            else:
                missed.add(i)
            continue
        for r in root['regions']:
            t = r['target']
            v = patches[t]
            if r.get('trigger', 'Attack') == 'Attack' and v['mode'] != 'Loop':
                if t not in changed and t not in missed:
                    copy = looped_voice(v)
                    if copy:
                        changed[t] = len(patches)
                        patches.append(copy)
                    else:
                        missed.add(t)
                if t in changed:
                    modified = True
                    r = r | dict(target=changed[t])
            regions.append(r)
        if modified:
            bank['roots'].append(len(patches))
            patches.append(root | dict(name=root['name']+' · 짧은 반복', regions=regions))
            additions.append(root['name'])
    return additions, len(changed) + direct_loops, sorted({patches[t]['name'] for t in missed})


def build(source, credits, dest, donor):
    with ZipFile(source) as z, ZipFile(credits) as notices:
        bank = manifest(z)
        initial = len(bank['roots'])
        stats = {}
        if donor:
            with ZipFile(donor) as d:
                stats = restore_replacement(bank, donor_index(d), json.loads(z.read('credits/preset-map.json')))
        additions, voices, skipped = make_loops(bank, z)
        descriptors = [v['soundfont'] for v in bank['patches'] if v.get('soundfont')]
        stats.update(original=initial, variants=len(additions), loop_voices=voices, skipped=skipped,
                     samples=len(bank['samples']), patches_with_fx=len(descriptors),
                     reverb=sum(bool(v['reverb']) for v in descriptors), chorus=sum(bool(v['chorus']) for v in descriptors),
                     exclusive=sum(bool(v['exclusive_class']) for v in descriptors))
        expected = {}
        with ZipFile(dest, 'x') as out:
            for i, s in enumerate(bank['samples']):
                if s['codec'] != 'flac':
                    raise ValueError('expected lossless FLAC')
                if 'pcm_ref' in s:
                    continue
                name = f'samples/{i}.flac'
                payload = concert.compact_flac(z.read(name))
                expected[name] = sha256(payload).digest()
                out.writestr(name, payload, ZIP_STORED)
            for name in notices.namelist():
                if name.startswith('credits/'):
                    data = notices.read(name)
                    expected[name] = sha256(data).digest()
                    out.writestr(name,data,ZIP_ZSTANDARD)
            out.writestr('instruments.json', json.dumps(bank,ensure_ascii=False,separators=(',',':')),ZIP_ZSTANDARD,compresslevel=9)
        with ZipFile(dest) as out:
            for name, digest in expected.items():
                if sha256(out.read(name)).digest() != digest:
                    raise ValueError('archive member mismatch: '+name)
            checked = manifest(out)
            names = {checked['patches'][i]['name']:i for i in checked['roots'][:initial]}
            for i in checked['roots'][initial:]:
                v = checked['patches'][i]
                original = checked['patches'][names[v['name'].removesuffix(' · 짧은 반복')]]
                if v['sample'] != original['sample']:
                    raise ValueError('root sample mapping mismatch')
                for a,b in zip(original['regions'], v['regions'], strict=True):
                    p,q = (checked['patches'][r['target']] for r in (a,b))
                    if p['sample'] != q['sample'] or a | dict(target=b['target']) != b:
                        raise ValueError('loop sample mapping mismatch')
        print(json.dumps(dict(file=dest.name,**stats),ensure_ascii=False), flush=True)


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ('source','credits','output'):
        parser.add_argument(key,type=Path)
    parser.add_argument('--donor',type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.error('choose a new output path')
    with TemporaryDirectory(dir=args.output.parent) as tmp:
        result = Path(tmp)/args.output.name
        build(args.source,args.credits,result,args.donor)
        os.link(result,args.output)
