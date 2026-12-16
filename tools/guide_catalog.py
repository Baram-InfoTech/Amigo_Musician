"""공개 예제 AMI에서 독립 HTML 문서의 프리셋 목록만 갱신한다."""
import argparse
import json
from pathlib import Path
from zipfile import ZipFile


ROOT = Path(__file__).resolve().parents[1]
PAGE = ROOT / 'docs/guide/instruments.html'
START = '<script type="application/json" id="presets">'


def note(k):
    return 'C C# D D# E F F# G G# A A# B'.split()[k % 12] + str(k // 12 - 1)


def keyboard(patch, technique):
    """src/piano.rs의 연주면과 같이 주법별 공백과 전환 건반을 제외한다."""
    if patch.get('regions'):
        keys = set()
        for zone in patch['regions']:
            if zone.get('technique', 0) == technique:
                lo, hi = zone['keys']
                keys.update(range(lo, hi+1))
    elif patch['family'] == 'Drums':
        keys = {patch['root'], *map(int, patch.get('keymap', {}))}
    else:
        keys = set(range(128))
    keys.difference_update(map(int, patch.get('switches', {})))
    runs = []
    for key in sorted(keys):
        if runs and runs[-1][1] + 1 == key:
            runs[-1][1] = key
        else:
            runs.append([key, key])
    return ', '.join(note(a) if a == b else f'{note(a)}–{note(b)}' for a, b in runs)


def extract():
    banks = []
    for name in ("examples/linked/first-light.ami", "engines/Samples/ArcadeBand.ami",
                 "samples/instruments/Amigo-Tracker-Originals.ami"):
        source = ROOT / name
        with ZipFile(source) as archive:
            # AMI 매니페스트와 HTML 내장 데이터는 표준 JSON 형식이다.
            bank = json.loads(archive.read('instruments.json'))
        if bank['version'] != 1:
            raise ValueError(name)
        rows = []
        for root in bank['roots']:
            patch = bank['patches'][root]
            techniques = patch.get('techniques') or ['기본']
            ranges = [keyboard(patch, i) for i in range(len(techniques))]
            if not all(ranges):
                raise ValueError((name, patch['name']))
            if len(set(ranges)) == 1:
                ranges = ranges[:1]
            rows.append([patch['name'], patch['family'], techniques, ranges])
        banks.append(dict(file=source.name, path=name, size=source.stat().st_size, rows=rows))
        print(name, len(rows))
    return banks


def update(check):
    page = PAGE.read_text(encoding='utf-8')
    head, block = page.split(START)
    _, tail = block.split('</script>', 1)
    # 한 프리셋을 한 줄에 두면 다음 배포 시 변경된 행만 검토할 수 있다.
    def encode(value):
        return json.dumps(value, ensure_ascii=False, separators=(',', ':')).replace('<', r'\u003c')

    blocks = []
    for bank in extract():
        rows = ',\n'.join(map(encode, bank.pop('rows')))
        blocks.append(encode(bank)[:-1] + ',"rows":[\n' + rows + '\n]}')
    data = '[\n' + ',\n'.join(blocks) + '\n]'
    output = head + START + '\n' + data + '\n</script>' + tail
    if check:
        if output != page:
            raise SystemExit('공개 악기 목록을 갱신하세요.')
    elif output != page:
        PAGE.write_text(output, encoding='utf-8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--check', action='store_true', help='기록된 목록과 배포 파일을 대조')
    update(parser.parse_args().check)
