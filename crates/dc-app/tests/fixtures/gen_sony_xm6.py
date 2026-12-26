#!/usr/bin/env python3
"""Generates the Sony WH-1000XM6, WF-1000XM6 and WH-1000XM4C fixtures (sony_v2_*xm6*_derived.txt,
sony_v2_xm4c_init_derived.txt) in this directory.

Run from anywhere:
    python3 crates/dc-app/tests/fixtures/gen_sony_xm6.py            # rewrite the fixtures
    python3 crates/dc-app/tests/fixtures/gen_sony_xm6.py --check    # fail if a committed fixture differs

Derives from: crates/dc-api/tests/fixtures/xm5_init_derived.txt and wf_xm5_init_derived.txt
(hand-derived from BudsLink sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5), with
the T1 function list naming the equalizer function 0x57 (type 04) and the noise control function
0x6D (type 19), and the exchanges of those two types.

Layouts (derived-doc: OP22007/Sony-Sound-Studio, src-tauri/src/discovery.rs, commit
c089ec8fa7766f6f0b5f0931c96be37a60739fcd, read 2026-12-21, reported from a WH-1000XM6 on firmware
3.1.5; the same bytes as BudsLink's `setEqualizer` and `setAmbientSoundControl`):
    56 04                                  the ten bands
    57 04 preset 0A band*10                the reply; a band is its gain + 6; preset A0 is Custom
    58 04 A0 0A band*10                    the write
    66 19 / 67 19 01 on mode voice level auto sensitivity
    68 19 01 on mode voice level auto sensitivity      the last two as last reported
For the WH-1000XM4C, noise control type 16 (duckysilicon/BudsLink 61fb995 sonySocketV2.js, and mos9527
ProtocolV2T1.hpp L5725-5744, 6d6296a; T1 function 0x6A):
    66 16 / 67 16 01 on mode nc voice level
For the WF-1000XM6 the same layouts are upstream's only (docs/sony-id-audit.md).

The values are the approved mock's (design/mock/brands/sonyv2.js, Desk Cans and Coast Buds). They
are synthetic, not observed: the owner has no v2 hardware. Framing is refit.py's, never our
encoder's.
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

GAINS = [4, 3, 1, 0, 0, -1, 0, 2, 3, 1]


def line(t, d, payload=None):
    if payload is None:
        return dict(t=t, dir=d, ack=True, typ=1, payload=b'', seq=0)
    return dict(t=t, dir=d, ack=False, typ=0x0c, payload=bytes(payload), seq=0)


def bands(op, gains):
    return [op, 0x04, 0xA0, 0x0A] + [g + 6 for g in gains]


def source(name, swaps):
    """The lines of a source fixture; `swaps` replaces payloads by their first two bytes."""
    text = open(os.path.join(API, name)).read()
    _, lines = refit.parse(text)
    assert refit.render(refit.renumber(lines)) == ''.join(r + '\n' for r in refit.raw_lines(text)), 'framer'
    out, left = [], dict(swaps)
    for l in lines:
        key = bytes(l['payload'][:2])
        if not l['ack'] and l['typ'] == 0x0c and key in left:
            l = dict(l, payload=bytes(left.pop(key)))
        out.append(l)
    assert not left, left
    return out


def headphones():
    return source('xm5_init_derived.txt', {
        b'\x07\x00': [0x07, 0x00, 4, 0x28, 0, 0x57, 0, 0x6D, 0, 0x25, 0],
        b'\x56\x00': [0x56, 0x04],
        b'\x57\x00': bands(0x57, GAINS),
        b'\x66\x17': [0x66, 0x19],
        b'\x67\x17': [0x67, 0x19, 1, 1, 1, 1, 12, 0, 0],
    })


def earbuds():
    """The source has no equalizer exchange (its type is turned off), so one goes between the case
    battery and the noise control: each GET follows the ack of the one before."""
    ls = source('wf_xm5_init_derived.txt', {
        b'\x07\x00': [0x07, 0x00, 5, 0x29, 0, 0x22, 0, 0x57, 0, 0x6D, 0, 0x25, 0],
        b'\x66\x15': [0x66, 0x19],
        b'\x67\x15': [0x67, 0x19, 1, 1, 1, 1, 12, 0, 0],
    })
    at = next(i for i, l in enumerate(ls) if l['payload'] == b'\x66\x19')
    get, reply, ack = ls[at], ls[at + 1], ls[at + 2]
    assert (reply['t'], ack['t'], ack['ack']) == (120, 120, True)
    return ls[:at] + [
        line(110, 'out', [0x56, 0x04]), reply, ack, line(130, 'in'), get,
        line(140, 'in', bands(0x57, GAINS)), line(140, 'out'),
    ] + ls[at + 3:]


def read_only():
    """The WH-1000XM4C has no speak-to-chat (the model table), so the exchanges of f6 0c and fa 0c go
    and the paired hosts are asked in place of the first."""
    ls = source('xm5_init_derived.txt', {
        b'\x07\x00': [0x07, 0x00, 5, 0x28, 0, 0x57, 0, 0x6A, 0, 0x25, 0, 0xE2, 0],
        b'\x56\x00': [0x56, 0x04],
        b'\x57\x00': bands(0x57, GAINS),
        b'\x66\x17': [0x66, 0x16],
        b'\x67\x17': [0x67, 0x16, 1, 1, 1, 2, 1, 12],
    })
    at = next(i for i, l in enumerate(ls) if l['payload'] == b'\xf6\x0c')
    hosts = next(l for l in ls if l['payload'] == b'\x36\x02')
    reply = next(l for l in ls if l['payload'][:2] == b'\x37\x02')
    power = [l for l in ls[at:] if l['t'] == 220]
    assert [(l['dir'], l['ack']) for l in power] == [('in', False), ('out', True)]
    return ls[:at] + [dict(hosts, t=210)] + power + [
        line(230, 'in'), dict(reply, t=240), line(240, 'out')]


def write(set_payload, get_payload, reply, t=1000):
    """A write at t (1000 is 14:28:01), the device's ack, our read-back GET and its reply."""
    return [line(t, 'out', set_payload), line(t + 10, 'in'), line(t + 10, 'out', get_payload),
            line(t + 20, 'in'), line(t + 30, 'in', reply), line(t + 30, 'out')]


def header(model, name, src, note):
    return '\n'.join([
        '# provenance: derived-upstream',
        '# upstream: BudsLink sonySocketV2.js (sendInit, _getCurrentState, _parseEqualizer, setEqualizer, '
        '_parseAmbientSoundControl, setAmbientSoundControl) and sonySocketBase.js (_encodeSonyMessage, '
        '_encodeAck), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5; derived-doc: Sony-Sound-Studio '
        'src-tauri/src/discovery.rs, commit c089ec8fa7766f6f0b5f0931c96be37a60739fcd',
        f'# model: {model}',
        '# protocol: v2',
        '# address: 02:00:00:00:00:01',
        f'# name: {name}',
        f'# derived-from: crates/dc-api/tests/fixtures/{src}, by gen_sony_xm6.py',
        f'# note: {note}; values are synthetic inputs, not observed',
    ]) + '\n'


INIT = 'Custom, bands 4 3 1 0 0 -1 0 2 3 1; Ambient, voice on, level 12, auto 00, sensitivity 00'
UP = [4, 3, 1, 0, 0, 6, 0, 2, 3, 1]
FIXTURES = {
    'sony_v2_xm6_init_derived.txt': (
        'WH-1000XM6', 'Desk Cans', 'xm5_init_derived.txt', 'T1 list 28 57 6D 25; ' + INIT, headphones()),
    'sony_v2_xm6_nc_write_derived.txt': (
        'WH-1000XM6', 'Desk Cans', 'xm5_init_derived.txt',
        'T1 list 28 57 6D 25; ' + INIT + '; at 1000 a write of noise cancelling, confirmed by the read-back',
        headphones() + write([0x68, 0x19, 1, 1, 0, 1, 12, 0, 0], [0x66, 0x19], [0x67, 0x19, 1, 1, 0, 1, 12, 0, 0])),
    'sony_v2_xm6_band_write_derived.txt': (
        'WH-1000XM6', 'Desk Cans', 'xm5_init_derived.txt',
        'T1 list 28 57 6D 25; ' + INIT + '; at 1000 a write of 1 kHz +6, confirmed by the read-back',
        headphones() + write(bands(0x58, UP), [0x56, 0x04], bands(0x57, UP))),
    'sony_v2_wf_xm6_init_derived.txt': (
        'WF-1000XM6', 'WF-1000XM6', 'wf_xm5_init_derived.txt', 'T1 list 29 22 57 6D 25; ' + INIT, earbuds()),
    'sony_v2_xm4c_init_derived.txt': (
        'WH-1000XM4C', 'WH-1000XM4C', 'xm5_init_derived.txt',
        'T1 list 28 57 6A 25 E2; Custom, bands 4 3 1 0 0 -1 0 2 3 1; Ambient, voice on, level 12, nc byte 02; '
        'upscaling on, pause on, auto power off when taken off', read_only()),
}


def main():
    bad = []
    for name, (model, dev, src, note, ls) in FIXTURES.items():
        body = header(model, dev, src, note) + refit.render(refit.renumber(ls))
        path = os.path.join(HERE, name)
        if CHECK:
            if not os.path.exists(path) or open(path).read() != body:
                bad.append(name)
        else:
            open(path, 'w').write(body)
    if bad:
        sys.exit('differs: ' + ', '.join(bad))


main()
