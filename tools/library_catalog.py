"""승인된 공개 음원의 이름, 이용 조건과 SHA-256을 오프라인용 카탈로그로 만든다."""
import argparse
import hashlib
import json
from pathlib import Path
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / 'src/library/official.json'


def catalog():
    # 공개 승인 목록에서 연습곡과 공개 모음만 허용한다. 테스트 자료는 제외한다.
    titles = json.loads((ROOT / 'docs/guide/songs.json').read_text(encoding='utf-8'))['titles']
    rows = []
    for line in (ROOT / 'packaging/public-media.sha256').read_text(encoding='utf-8').splitlines():
        if '  ' not in line:
            continue
        sha, path = line.split('  ', 1)
        src = ROOT / path
        if not path.startswith(('samples/modules/', 'samples/instruments/', 'engines/Samples/')):
            continue
        if src.suffix not in ('.amm', '.ami', '.aml'):
            continue
        if hashlib.sha256(src.read_bytes()).hexdigest() != sha:
            raise ValueError(path)
        row = dict(file=path, sha256=sha, size=src.stat().st_size, title=src.stem, details='',
                   source='https://github.com/Baram-InfoTech/Amigo_Musician/blob/main/MUSIC.md',
                   terms='MUSIC.md · credits/ · licenses/', requires=[])
        if src.name in titles:
            row['title'] = ' · '.join(titles[src.name])
        if src.suffix == '.aml':
            row['requires'] = json.loads(src.read_text(encoding='utf-8'))['paths']
        else:
            with ZipFile(src) as z:
                if src.suffix == '.ami':
                    bank = json.loads(z.read('instruments.json'))
                    row['details'] = ' · '.join(bank['patches'][i]['name'] for i in bank['roots'])
                else:
                    song = json.loads(z.read('song.json' if 'song.json' in z.namelist() else 'performance.json'))
                    row['details'] = f"{song['bpm']:g} BPM · " + (song.get('song_info') or {}).get('composer', '')
                    row['requires'] = sorted({r['bank'] for r in song.get('instruments', [])})
        if path.startswith('engines/Samples/'):
            row['terms'] = 'CC0 1.0 · DiscoShark.txt / HopscotchHeights.txt'
        if row['requires']:
            row['requires'] = list(dict.fromkeys(row['requires']))
        rows.append(row)
    allowed = {row['file'] for row in rows}
    for row in rows:
        for name in row['requires']:
            if Path(name).name != name or str(Path(row['file']).with_name(name).as_posix()) not in allowed:
                raise ValueError(name)
    return json.dumps(rows, indent=2, ensure_ascii=False) + '\n'


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true')
    if parser.parse_args().check:
        if OUTPUT.read_text(encoding='utf-8') != catalog():
            raise SystemExit('공개 음원 카탈로그를 갱신하세요.')
    else:
        OUTPUT.write_text(catalog(), encoding='utf-8')
