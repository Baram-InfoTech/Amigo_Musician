"""Create an audible positive control from OpenMPT's dct_smp_note_test.it."""
import argparse
from pathlib import Path
import struct

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("source", type=Path)
parser.add_argument("output", type=Path)
args = parser.parse_args()
data = bytearray(args.source.read_bytes())
if data[:4] != b"IMPM" or b"Sample Dupe Test" not in data:
    parser.error("expected dct_smp_note_test.it")
orders, instruments, samples, patterns = struct.unpack_from("<4H", data, 32)
addresses = struct.unpack_from(f"<{instruments}I", data, 192 + orders)
if instruments != 4 or patterns != 1:
    parser.error("unexpected instrument or pattern count")

# The original tests *non*-matches by phase cancellation. Play a single
# channel that deliberately matches (note/cut, sample/off, instrument/fade).
data[48] = 32
for address, (kind, action) in zip(addresses, [(1, 0), (2, 1), (3, 2)]):
    data[address + 17:address + 20] = bytes((1, kind, action))
    struct.pack_into("<H", data, address + 20, 128)
notes = {0: (60, 1), 2: (64, 1), 4: (60, 1),
         8: (60, 2), 10: (64, 2), 12: (62, 2),
         16: (60, 3), 18: (63, 3), 20: (67, 3), 25: (254, 3)}
pattern = bytearray()
for row in range(32):
    if row in notes:
        pattern.extend((0x81, 3, *notes[row]))
    pattern.append(0)
struct.pack_into("<I", data, 192 + orders + 4 * (instruments + samples), len(data))
data.extend(struct.pack("<HHI", len(pattern), 32, 0) + pattern)
args.output.write_bytes(data)
