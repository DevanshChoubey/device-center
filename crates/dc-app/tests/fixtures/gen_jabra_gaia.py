#!/usr/bin/env python3
"""Generates the fixtures of the Jabra earbuds with Qualcomm's frames (elite_5_derived.txt, elite_3_derived.txt) in this directory.

Run from anywhere:
    python3 crates/dc-app/tests/fixtures/gen_jabra_gaia.py            # rewrite the fixtures
    python3 crates/dc-app/tests/fixtures/gen_jabra_gaia.py --check    # fail if a committed fixture differs

Layouts and values (derived-doc: Omega-Destroyer/PairFree 67877f47ebce79ce2893799384f36ee48eb0e36e, docs/jabra/PROTOCOL.md L135-L168 and L222-L226,
read 2026-12-29; from Jabra's own app, tried on no real pair):
    FF 03 00 length  00 67 (00 1D for the equalizer's bands)  command (feature << 9 | kind << 7 | operation; kind 0 a command, 2 an answer)  payload
The features and the values are made up; they are the mock's (design/mock/brands/jabra.js, Gym Buds and Bus Buds). The order of the questions is
the session's. Written from the layout, never by our encoder.
"""
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))


def frame(feature, kind, operation, payload):
    command = feature << 9 | kind << 7 | operation
    vendor = 0x1D if feature == 5 and operation >= 5 else 0x67
    return bytes([0xFF, 3, 0, len(payload), 0x00, vendor, command >> 8, command & 0xFF, *payload])


def hexed(data):
    return ' '.join(f'{b:02x}' for b in data)


def stream(exchanges):
    lines, t = [], 0
    for feature, operation, asked, answer in exchanges:
        lines.append(f'{t} out {hexed(frame(feature, 0, operation, asked))}')
        t += 10
        lines.append(f'{t} in {hexed(frame(feature, 2, operation, answer))}')
    return '\n'.join(lines) + '\n'


def told(feature):
    return (2, 1, [feature], [])


def bands(*these):
    """The answer with the bands: hertz, width times 4096, a filter and the gain in sixtieths of a decibel."""
    out = [0, 4]
    for hertz, gain in these:
        out += [hertz >> 8, hertz & 0xFF, 0x10, 0x00, 13, *gain.to_bytes(2, 'big', signed=True)]
    return out


ELITE_5 = [
    (1, 1, [], [0, 3, 1, 4, 1, 5, 1, 7, 1, 9, 1, 10, 1, 12, 1, 13, 1, 16, 1]),
    (5, 1, [], [80, 85, 90]),
    (4, 7, [0], [4]), (7, 2, [], [0, 4, 6, 6, 6, 6, 6]),
    (16, 1, [], [1]), (16, 7, [], [2]),
    (10, 4, [], [1]), (10, 6, [], [2, 1, 0]), (4, 5, [0], [1]), (3, 1, [], [1]), (16, 3, [], [2]), (16, 5, [], [2]),
    told(5), told(10), told(4), told(3), told(16),
    (4, 3, [0], [1]), (5, 5, [0, 4], bands((100, 0), (400, 0), (1500, 0), (4000, 0), (9000, 0))),
]
# No noise cancelling, and nothing that notices whether an earbud is worn.
ELITE_3 = [
    (1, 1, [], [0, 3, 1, 4, 1, 5, 1, 7, 1, 13, 1]),
    (5, 1, [], [60, 65, 70]),
    (4, 7, [0], [4]), (7, 2, [], [0, 4, 6, 6, 6, 6, 10]),
    (4, 1, [0], [1]), (4, 5, [0], [2]), (3, 1, [], [2]),
    told(5), told(4), told(3),
    (4, 3, [0], [0]), (5, 5, [0, 4], bands((80, 216), (300, -118), (1000, 0), (3000, 0), (10000, 0))),
]
FIXTURES = {
    'elite_5_derived.txt': ('Jabra Elite 5', ELITE_5, 'every feature this app reads'),
    'elite_3_derived.txt': ('Jabra Elite 3', ELITE_3, 'HearThrough, the own voice, the equalizer and the batteries only'),
}


def main():
    bad = []
    for name, (model, exchanges, note) in FIXTURES.items():
        head = '\n'.join([
            '# provenance: derived-doc',
            '# source: Omega-Destroyer/PairFree docs/jabra/PROTOCOL.md L135-L168, L222-L226, commit 67877f47ebce79ce2893799384f36ee48eb0e36e, read 2026-12-29',
            f'# model: {model}',
            '# address: 02:00:00:00:00:01',
            f'# name: {model}',
            '# derived-from: none, by gen_jabra_gaia.py',
            f'# note: {note}; the features and values are synthetic inputs, not observed',
        ]) + '\n'
        body, path = head + stream(exchanges), os.path.join(HERE, name)
        if '--check' in sys.argv[1:]:
            if not os.path.exists(path) or open(path).read() != body:
                bad.append(name)
        else:
            open(path, 'w').write(body)
    if bad:
        sys.exit('differs: ' + ', '.join(bad))


main()
