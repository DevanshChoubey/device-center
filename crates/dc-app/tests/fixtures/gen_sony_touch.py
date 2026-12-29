#!/usr/bin/env python3
"""Generates the Sony v2 Touch Controls fixtures (sony_v2_*touch*_derived.txt,
sony_v2_wf_limited_derived.txt) in this directory.

Run from anywhere:
    python3 crates/dc-app/tests/fixtures/gen_sony_touch.py            # rewrite the fixtures
    python3 crates/dc-app/tests/fixtures/gen_sony_touch.py --check    # fail if a committed fixture differs

Derives from: crates/dc-api/tests/fixtures/wf_xm5_init_derived.txt (hand-derived from BudsLink
sonySocketV2.js, commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5), with the T1 function list
changed and, where the list names them, our GETs of the touch sensor functions (F6 03) and the
noise control cycle (66 30) after the paired hosts, as the session reads them (dc-api
`SETTING_READS`; placed as in dc-api's `tests/v2/touch.rs` streams). The replies are laid out as sonySocketV2.js reads them:
`_parseButtonModesLeftRight` (:699-713, `F7 03 02 left right`, ButtonModes :175-182: 00 noise
control, 10 volume, 20 playback, FF nothing) and `_parseAmbientSoundButton` (:735-760,
`67 30 mode`, AmbientButtonMode :184-189: 01 NC/ambient/off, 02 NC/ambient, 03 NC/off,
04 ambient/off). A write is `setButtonModesLeftRight` (:715-724, `F8 03 02 left right`) or
`setAmbientSoundButton` (:762-786, `68 30 mode`), then our read-back GET (rule A5).

Last of all the device is asked which functions each side can have (`F0 03`; `F0 0E` in the limited form), as Sony's app
does (mos9527/SonyHeadphonesClient 04fedec ProtocolV2T1.hpp L10943, L11089); the synthetic answer lists the four of the model
table. The limited one acknowledges the question and does not answer it.

The values are the approved mock's (design/mock/index.html `pageSonyTouch`, `D.walk`: Walk Buds,
a Sony LinkBuds S, left Noise control, right Playback, the cycle Noise cancelling, Ambient sound;
`stouch-unrec`: right 0x45). They are synthetic, not observed: the owner has no v2 hardware.

Framing is refit.py's (crates/dc-api/tests/fixtures), written from upstream sonySocketBase.js
(`_encodeSonyMessage`, `_encodeAck`), never from our encoder; sequence numbers are renumbered
from the order of the lines.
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

SOURCE = 'wf_xm5_init_derived.txt'
UPSTREAM = ('# upstream: BudsLink sonySocketV2.js (sendInit, _getCurrentState, _getButtonModesLeftRight, '
            '_parseButtonModesLeftRight, setButtonModesLeftRight, _getAmbientSoundButton, _parseAmbientSoundButton, '
            'setAmbientSoundButton) and sonySocketBase.js (_encodeSonyMessage, _encodeAck), commit '
            'c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5')


def line(t, d, payload=None):
    if payload is None:
        return dict(t=t, dir=d, ack=True, typ=1, payload=b'', seq=0)
    return dict(t=t, dir=d, ack=False, typ=0x0c, payload=bytes(payload), seq=0)


def base(t1):
    _, lines = refit.parse(open(os.path.join(API, SOURCE)).read())
    out = []
    for l in lines:
        if l['dir'] == 'in' and not l['ack'] and l['typ'] == 0x0c and l['payload'][:2] == b'\x07\x00':
            pl = [0x07, 0x00, len(t1)]
            for i in t1:
                pl += [i, 0x00]
            l = dict(l, payload=bytes(pl))
        out.append(l)
    return out


def write(set_payload, get_payload, reply, t=1000):
    """A write at t (1000 is 14:28:01), the device's ack, our read-back GET and its reply
    (`None`: the device never answers it, as in xm4_mock_write_pause_never_derived.txt)."""
    ls = [line(t, 'out', set_payload), line(t + 10, 'in'), line(t + 10, 'out', get_payload),
          line(t + 20, 'in')]
    return ls + ([] if reply is None else [line(t + 30, 'in', reply), line(t + 30, 'out')])


def insert_after(lines, t, d, ack, new):
    """`new` after the first line at time t with direction d and ack flag."""
    for i, l in enumerate(lines):
        if l['t'] == t and l['dir'] == d and l['ack'] == ack:
            return lines[:i + 1] + new + lines[i + 1:]
    raise SystemExit(f'no line {t} {d}')


def side(key, functions):
    # key, touch sensor, the first function, the count; then each with one tap that does something
    out = [key, 0x00, functions[0], len(functions)]
    for f in functions:
        out += [f, 0x01, 0x00, 0x00, 0x00]
    return out


def choices(t, left, right):
    return [line(t, 'out', [0xF0, 0x03]), line(t + 10, 'in'),
            line(t + 20, 'in', [0xF1, 0x03, 0x02] + side(0x00, left) + side(0x01, right)), line(t + 20, 'out')]


def walk(left, right, cycle, own=None):
    """The session sends its next GET once the device acks the one before, so the touch GET goes
    out after the ack of the paired-hosts GET (290) and the cycle GET after the ack of the touch
    GET; the replies follow in order."""
    ls = insert_after(base([0x29, 0x22, 0x51, 0x68, 0xF3, 0x69, 0x25]), 290, 'in', True,
                      [line(290, 'out', [0xF6, 0x03])])
    return ls + [line(310, 'in'), line(310, 'out', [0x66, 0x30]),
                 line(320, 'in', [0xF7, 0x03, 0x02, left, right]), line(320, 'out'),
                 line(330, 'in'), line(340, 'in', [0x67, 0x30, cycle]), line(340, 'out')] \
        + choices(340, *(own or [[0x00, 0x10, 0x20, 0xFF]] * 2))


def header(model, note):
    return '\n'.join([
        '# provenance: derived-upstream',
        UPSTREAM,
        f'# model: {model}',
        '# protocol: v2',
        '# address: 02:00:00:00:00:01',
        '# name: Walk Buds',
        f'# derived-from: crates/dc-api/tests/fixtures/{SOURCE}, by gen_sony_touch.py',
        f'# note: {note}; values are synthetic inputs, not observed',
    ]) + '\n'


WALK = 'T1 list 29 22 51 68 F3 69 25; left 00 (noise control), right 20 (playback), cycle 02 (noise cancelling, ambient sound)'
FIXTURES = {
    'sony_v2_walk_touch_derived.txt': ('LinkBuds S', WALK, walk(0x00, 0x20, 0x02)),
    'sony_v2_walk_touch_write_derived.txt': (
        'LinkBuds S', WALK + '; at 1000 a write of left 10 (volume), right 20, confirmed by the read-back',
        walk(0x00, 0x20, 0x02) + write([0xF8, 0x03, 0x02, 0x10, 0x20], [0xF6, 0x03], [0xF7, 0x03, 0x02, 0x10, 0x20])),
    'sony_v2_walk_touch_never_derived.txt': (
        'LinkBuds S', WALK + '; at 1000 a write of left 10 (volume), right 20, acknowledged, and a read-back GET the '
        'device acknowledges and never answers; at 40000 (14:28:40, "Try again", after the unanswered read-back is no longer owed, as in xm4_mock_write_retry_derived.txt) the same write, confirmed by the read-back',
        walk(0x00, 0x20, 0x02) + write([0xF8, 0x03, 0x02, 0x10, 0x20], [0xF6, 0x03], None)
        + write([0xF8, 0x03, 0x02, 0x10, 0x20], [0xF6, 0x03], [0xF7, 0x03, 0x02, 0x10, 0x20], t=40000)),
    'sony_v2_walk_touch_unrec_derived.txt': (
        'LinkBuds S', 'T1 list 29 22 51 68 F3 69 25; left 00 (noise control), right 45 (not in ButtonModes), cycle 02',
        walk(0x00, 0x45, 0x02)),
    'sony_v2_walk_touch_own_derived.txt': (
        'LinkBuds S', WALK + '; the device lists 21 (tracks) for the left side as well, and 20 and FF alone for the right one',
        walk(0x00, 0x20, 0x02, [[0x00, 0x10, 0x20, 0x21, 0xFF], [0x20, 0xFF]])),
    'sony_v2_walk_cycle_write_derived.txt': (
        'LinkBuds S', WALK + '; at 1000 a write of the cycle 03 (noise cancelling, off), confirmed by the read-back',
        walk(0x00, 0x20, 0x02) + write([0x68, 0x30, 0x03], [0x66, 0x30], [0x67, 0x30, 0x03])),
    'sony_v2_wf_limited_derived.txt': (
        'WF-1000XM5', 'T1 list 29 22 51 68 FE 25: only ASSIGNABLE_SETTING_WITH_LIMITATION (sonyConfig.js :507), so no touch GET; the question F0 0E is not answered',
        base([0x29, 0x22, 0x51, 0x68, 0xFE, 0x25]) + [line(300, 'out', [0xF0, 0x0E]), line(310, 'in')]),
}


def main():
    # The framer is checked against the hand-derived source first.
    text = open(os.path.join(API, SOURCE)).read()
    _, lines = refit.parse(text)
    assert refit.render(refit.renumber(lines)) == ''.join(r + '\n' for r in refit.raw_lines(text)), 'framer'
    bad = []
    for name, (model, note, ls) in FIXTURES.items():
        body = header(model, note) + refit.render(refit.renumber(ls))
        path = os.path.join(HERE, name)
        if CHECK:
            if not os.path.exists(path) or open(path).read() != body:
                bad.append(name)
        else:
            open(path, 'w').write(body)
    if bad:
        sys.exit('differs: ' + ', '.join(bad))


main()
