#!/usr/bin/env python3
"""Generates the fixtures of Sony v2 devices that list settings themselves (sony_v2_own*_derived.txt,
sony_v2_clip_own_derived.txt) in this directory.

Run from anywhere:
    python3 crates/dc-app/tests/fixtures/gen_sony_listed.py            # rewrite the fixtures
    python3 crates/dc-app/tests/fixtures/gen_sony_listed.py --check    # fail if a committed fixture differs

Derives from: crates/dc-api/tests/fixtures/wf_xm5_init_derived.txt and sony_v2_clip_init_derived.txt here,
with more functions in the T1 list, and the exchanges of those functions after the rest.

Layouts (derived-doc: mos9527/SonyHeadphonesClient 04fedecb36ba26f57b0523962da947a1fa80ceb4, read 2026-12-28 and
2026-12-29, libmdr/include/mdr/Generated/ProtocolV2T1.hpp; the names and the ways of listening as a real WF-1000XM5 and
a real LinkBuds Clip report them, tests/WF-1000XM5-6.1.0 and tests/WF-LC900-2.0.3-listening):
    D0 slot 01 / D1 slot kind 01 len name len summary (kind 1: count, then 01 len name len summary each)
    D6 slot / D7 slot kind value           a general setting; 00 is on
    12 02 / 13 02 codec                    10 is LDAC
    E6 way / E7 way value (room)           a way of listening: 03 or 09 music, 04 cinema, 06 voice, 07 leakage; 00 is on
    E2 way / E3 way value                  whether the device would take it now; 00 is yes
    F6 what / F7 what value                0A volume, 0F head gestures, 00 vibration; 00 is on
    26 what / 27 what value                0C battery care, 06 power saving; 00 is on
Which functions stand together in one list is synthetic for the WF-1000XM5, and so are the values: they are the approved
mock's (design/mock/brands/sonyv2.js, Tour Buds), but no way of listening is on, so that one can be asked for. The list of
the LinkBuds Clip is the part of the real one that this app uses.

Framing is refit.py's (crates/dc-api/tests/fixtures), never our encoder's.
"""
import importlib.util
import os
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
API = os.path.join(HERE, '..', '..', '..', 'dc-api', 'tests', 'fixtures')
CHECK = '--check' in sys.argv[1:]

spec = importlib.util.spec_from_file_location('refit', os.path.join(API, 'refit.py'))
refit = importlib.util.module_from_spec(spec)
spec.loader.exec_module(refit)

ON, OFF = 0, 1


def line(t, d, payload=None):
    if payload is None:
        return dict(t=t, dir=d, ack=True, typ=1, payload=b'', seq=0)
    return dict(t=t, dir=d, ack=False, typ=0x0c, payload=bytes(payload), seq=0)


def base(path, t1):
    _, lines = refit.parse(open(path).read())
    listed = [0x07, 0x00, len(t1)] + [b for i in t1 for b in (i, 0x00)]
    swap = lambda l: not l['ack'] and l['typ'] == 0x0c and l['payload'][:2] == b'\x07\x00'
    return [dict(l, payload=bytes(listed)) if swap(l) else l for l in lines]


def exchanges(t, pairs):
    """Each question goes out after the device took the one before; the answers follow in order. Returns the lines
    and the time of the last answer."""
    out = []
    for i, (question, answer) in enumerate(pairs):
        at = t + 20 * i
        out.append((at, 2, line(at, 'out', question)))
        out.append((at + 20, 1, line(at + 20, 'in')))
        if answer is not None:
            out.append((at + 30, 0, line(at + 30, 'in', answer)))
            out.append((at + 30, 1, line(at + 30, 'out')))
    return [l for _, _, l in sorted(out, key=lambda x: x[:2])], t + 20 * len(pairs) + 10


def text(name):
    return [len(name)] + list(name.encode())


def name(slot, called, steps=()):
    more = [len(steps)] if steps else []
    for step in steps:
        more += [1] + text(f'{called}_ELEM_{step}') + text(f'{called}_ELEM_{step}_SUMMARY')
    return [0xD0, slot, 1], [0xD1, slot, 1 if steps else 0, 1] + text(called) + text(f'{called}_SUMMARY') + more


def own(path, t1, names, values):
    ls = base(path, t1)
    more, t = exchanges(300, names)
    ls += more
    more, _ = exchanges(t, values)
    return ls + more


XM5 = os.path.join(API, 'wf_xm5_init_derived.txt')
CLIP = os.path.join(HERE, 'sony_v2_clip_init_derived.txt')
SENSITIVITY = ('TAP_SENSITIVITY_SETTING', ('LOW', 'HIGH'))


def buds():
    return own(XM5, [0x29, 0x22, 0x68, 0x25, 0x12, 0x26, 0x2C, 0xD1, 0xD2, 0xD3, 0xE4, 0xE5, 0xE6, 0xE8, 0xE9, 0xF0, 0xFA, 0xFF], [
        name(0xD1, 'TOUCH_PANEL_SETTING'), name(0xD2, *SENSITIVITY), name(0xD3, 'SIDETONE_SETTING'),
    ], [
        ([0x12, 2], [0x13, 2, 0x10]),
        ([0xE6, 3], [0xE7, 3, OFF, 1]),
        ([0xE6, 4], [0xE7, 4, OFF]),
        ([0xE6, 6], [0xE7, 6, OFF]),
        ([0xE6, 7], [0xE7, 7, OFF]),
        ([0xF6, 0x0A], [0xF7, 0x0A, OFF]),
        ([0xD6, 0xD1], [0xD7, 0xD1, 0, ON]),
        ([0xD6, 0xD2], [0xD7, 0xD2, 1, 0]),
        ([0xF6, 0x0F], [0xF7, 0x0F, OFF]),
        ([0xF6, 0x00], [0xF7, 0x00, ON]),
        ([0xD6, 0xD3], [0xD7, 0xD3, 0, OFF]),
        ([0x26, 0x0C], [0x27, 0x0C, OFF]),
        ([0x26, 0x06], [0x27, 0x06, OFF]),
    ])


def clip():
    return own(CLIP, [0x29, 0x22, 0x50, 0x12, 0xD3, 0xE6, 0xE8, 0xE9, 0xEB, 0xFA], [name(0xD3, *SENSITIVITY)], [
        ([0x12, 2], [0x13, 2, 0x02]),
        ([0xE6, 9], [0xE7, 9, OFF, 2]),
        ([0xE6, 6], [0xE7, 6, OFF]),
        ([0xE6, 7], [0xE7, 7, OFF]),
        ([0xF6, 0x0A], [0xF7, 0x0A, OFF]),
        ([0xD6, 0xD3], [0xD7, 0xD3, 1, 0]),
    ])


def header(model, called, src, note):
    return '\n'.join([
        '# provenance: derived-upstream',
        '# upstream: BudsLink sonySocketV2.js and sonySocketBase.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5; '
        'derived-doc: mos9527/SonyHeadphonesClient ProtocolV2T1.hpp, commit 04fedecb36ba26f57b0523962da947a1fa80ceb4',
        f'# model: {model}',
        '# protocol: v2',
        '# address: 02:00:00:00:00:01',
        f'# name: {called}',
        f'# derived-from: {src}, by gen_sony_listed.py',
        f'# note: {note}; values are synthetic inputs, not observed',
    ]) + '\n'


OWN = 'the settings the device lists itself, each with its answer; no way of listening is on'
FROM = 'crates/dc-api/tests/fixtures/wf_xm5_init_derived.txt'
FIXTURES = {
    'sony_v2_own_derived.txt': ('WF-1000XM5', 'Tour Buds', FROM, OWN, buds()),
    'sony_v2_own_refused_derived.txt': (
        'WF-1000XM5', 'Tour Buds', FROM, OWN + '; at 1000 it is asked whether it would take the cinema, and says no',
        buds() + [line(1000, 'out', [0xE2, 4]), line(1010, 'in'), line(1020, 'in', [0xE3, 4, 1]), line(1020, 'out')]),
    'sony_v2_clip_own_derived.txt': (
        'LinkBuds Clip', 'LinkBuds Clip', 'sony_v2_clip_init_derived.txt', OWN, clip()),
}


def main():
    bad = []
    for file, (model, called, src, note, ls) in FIXTURES.items():
        body = header(model, called, src, note) + refit.render(refit.renumber(ls))
        path = os.path.join(HERE, file)
        if CHECK:
            if not os.path.exists(path) or open(path).read() != body:
                bad.append(file)
        else:
            open(path, 'w').write(body)
    if bad:
        sys.exit('differs: ' + ', '.join(bad))


main()
