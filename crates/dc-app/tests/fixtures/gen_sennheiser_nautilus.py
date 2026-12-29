#!/usr/bin/env python3
"""Generates the fixtures of the Sennheiser headphones with packets of their own (momentum_3_derived.txt, pxc_550_ii_derived.txt) here.

Run from anywhere:
    python3 crates/dc-app/tests/fixtures/gen_sennheiser_nautilus.py            # rewrite the fixtures
    python3 crates/dc-app/tests/fixtures/gen_sennheiser_nautilus.py --check    # fail if a committed fixture differs

Layouts and values (derived-doc: Omega-Destroyer/PairFree 67877f47ebce79ce2893799384f36ee48eb0e36e, docs/sennheiser/PROTOCOL.md section 4.10
and data/sennheiser/nautilus.json, read 2026-12-29; from the maker's own app, tried on no real pair):
    2A  EB FE 01 00 01 00 00 00  length (2, low first)  CRC-8 (07, from FF)  00  module 00 [part 00] command 00 payload  2A
    inside, 2A is written 3F 2F and 3F is written 3F 3F
The values are made up; they are the mock's (design/mock/brands/sennheiser.js, Train Cans and Plane Cans). The order of the questions is the
session's. Written from the layout, never by our encoder.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def crc8(data):
    crc = 0xFF
    for byte in data:
        for bit in range(7, -1, -1):
            over = (crc >> 7) ^ (byte >> bit & 1)
            crc = (crc << 1 & 0xFF) ^ (7 if over else 0)
    return crc


def packet(body):
    inside = [0xEB, 0xFE, 1, 0, 1, 0, 0, 0, len(body) & 0xFF, len(body) >> 8, crc8(body), 0, *body]
    out = []
    for byte in inside:
        out += {0x2A: [0x3F, 0x2F], 0x3F: [0x3F, 0x3F]}.get(byte, [byte])
    return ' '.join(f'{b:02x}' for b in [0x2A, *out, 0x2A])


def ask(header, asked, answer):
    return bytes([*header, *asked]), bytes([*header, *answer])


PAUSE = [8, 0, 0xEF, 0, 1, 0]
DIRECTOR = [4, 0]
MOMENTUM_3 = [
    ask([0x12, 0, 3, 0], [], [85, 0]),
    ask([0x17, 0, 9, 0], [], [3, 0]),
    ask(PAUSE, [2, 0], [1]),
    ask([7, 0, 5, 0], [], [1]),
    ask([7, 0, 3, 0], [], [0, 0]),
    ask([0x0A, 0, 0x10, 0], [], [10]),
]
PXC_550_II = [
    # 3.6 volts, and the third of five steps
    ask([0x12, 0, 1, 0], [], [0x10, 0x0E, 3, 0]),
    ask([0x17, 0, 4, 0], [], [2, 0]),
    ask([0x0A, 0, 8, 0], [], [2, 0]),
    ask([0x0A, 0, 0xFF, 0, 8, 0], DIRECTOR, [0, 0]),
    ask([0x0A, 0, 0xFF, 0, 2, 0], DIRECTOR, [2, 0]),
    ask([0x0A, 0, 0xFF, 0, 4, 0], DIRECTOR, [1, 0]),
    ask([0x0A, 0, 0xFF, 0, 0x0A, 0], DIRECTOR, [0, 0]),
    ask([0x0A, 0, 4, 0], [], [1, 0]),
    ask(PAUSE, [2, 0], [0]),
    ask([7, 0, 5, 0], [], [2]),
    ask([7, 0, 3, 0], [], [1, 0]),
]
FIXTURES = {
    'momentum_3_derived.txt': ('Momentum 3 Wireless', 'MOMENTUM 3', MOMENTUM_3, 'L8-L530'),
    'pxc_550_ii_derived.txt': ('PXC 550-II', 'PXC 550-II', PXC_550_II, 'L1144-L1880'),
}


def main():
    bad = []
    for name, (model, bluetooth, exchanges, lines) in FIXTURES.items():
        text = [
            '# provenance: derived-doc',
            '# source: https://github.com/Omega-Destroyer/PairFree at 67877f47ebce79ce2893799384f36ee48eb0e36e, '
            f'data/sennheiser/nautilus.json {lines} (the maker\'s file) and docs/sennheiser/PROTOCOL.md section 4.10, read 2026-12-29',
            f'# model: {model}',
            '# address: 02:00:00:00:00:01',
            f'# name: {bluetooth}',
            '# note: synthetic, by gen_sennheiser_nautilus.py: every value is made up',
        ]
        for i, (asked, answer) in enumerate(exchanges):
            text += [f'{i * 10} out {packet(asked)}', f'{i * 10 + 10} in {packet(answer)}']
        body, path = '\n'.join(text) + '\n', os.path.join(HERE, name)
        if '--check' in sys.argv[1:]:
            if not os.path.exists(path) or open(path).read() != body:
                bad.append(name)
        else:
            open(path, 'w').write(body)
    if bad:
        sys.exit('differs: ' + ', '.join(bad))


main()
