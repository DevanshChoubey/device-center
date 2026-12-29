#!/usr/bin/env python3
"""Generates the Galaxy Buds Pro mock-state fixtures (galaxy_mock_*_derived.txt) in this directory.

Run from anywhere:
    python3 crates/dc-app/tests/fixtures/gen_galaxy.py            # rewrite the fixtures
    python3 crates/dc-app/tests/fixtures/gen_galaxy.py --check    # fail if a committed fixture differs

Derives from: crates/dc-app/tests/fixtures/galaxy_buds_pro_init_derived.txt (hand-written init
exchange, derived-upstream from BudsLink commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5) with the
values of design/mock/index.html:515-522 (gbp: L64 R61 case 82, noise cancelling, level 1, ambient
level 2, equalizer Dynamic, voice detection off, wait 10 s, one earbud on, lock off, double tap on,
sidetone off, balance 16, touch noise control on both sides, cycle {ambient, anc} per side, custom
{off, 2, 2, tone 2}, firmware R190XXU0AWA1), commit ad7aa27. The committed fixtures must equal this
script's output byte for byte.

Framing and byte layouts are written from upstream, never from our encoder:
  - framing: galaxyBudsSocket.js `_encode` (:128-135): start fd, size (id + payload + 2) as u16 LE,
    id, payload, CRC16 as u16 LE, end dd; `_checksum` (:53-58) with `crc16Tab` of galaxyBudsConfig.js
    (:49-); the table below is copied from there (it is the CRC-16/XMODEM table, poly 0x1021).
  - extended status 0x61: `_parseExtendedStatusUpdate` (:526-690), the Buds Pro branch.
  - status push 0x60: `_parseStatusUpdate` (:507-524); firmware 0x68: processData (:142-218), `_parseFirmwareVersion` (:224-232).
  - setters: `setNCModes` ... `setCustomizeAmbientSound` (:715-889).
The round trip of the unmodified source fixture is checked first, so the framer is validated
against the existing hand-written frames.

What a write fixture settles (the targets are what the page tasks click or drag to):
  mode    click "Ambient Sound"               -> 0x78 [02]
  anc     click "Level 0"                     -> 0x83 [00]
  amb     drag the slider to its end (3)      -> 0x84 [03]       (the fixture's mode is ambient)
  detect  flip "Voice detection"              -> 0x7a [01]
  tmo     click "15 s"                        -> 0x7b [02]
  custom  flip "Custom ambient sound" on      -> 0x82 [01 02 02 02]
  sidetone flip "Sidetone"                    -> 0x8b [01]
  bal     drag the slider to its end (32)     -> 0x8f [20]
  touch   click "Other (left action)"         -> 0x92 [05 02]
  cycle   tick the left earbud's "Off"        -> 0x79 [01 01 01 01 01 01]
          (the fixture's right earbud has all three: with the mock's two the write is refused, as
          the sources give its bytes in another order, docs/galaxy-id-audit.md)
  lock    flip "Lock the touchpad"            -> 0x90 [01]
And on the models of `RECORDED`, whose status is a recorded one with the mock's values put in:
  adaptive click "Adaptive" (Buds4 Pro)       -> 0x78 [03]
  eq      click "Bass boost" (Buds2 Pro)      -> 0x86 [01]
  latency flip "Low latency" (Buds2 Pro)      -> 0x85 [01]
The bytes of those three and their sources: docs/galaxy-id-audit.md and the ids' notes in
crates/dc-protocol/src/galaxy/guard.rs.
A replay is in lockstep: a write whose bytes differ from the next `out` line closes the link.
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, 'galaxy_buds_pro_init_derived.txt')
CHECK = '--check' in sys.argv[1:]

# crc16Tab, galaxyBudsConfig.js:49- (c7d169b).
CRC_TAB = [
    0x0000, 0x1021, 0x2042, 0x3063, 0x4084, 0x50a5, 0x60c6, 0x70e7,
    0x8108, 0x9129, 0xa14a, 0xb16b, 0xc18c, 0xd1ad, 0xe1ce, 0xf1ef,
    0x1231, 0x0210, 0x3273, 0x2252, 0x52b5, 0x4294, 0x72f7, 0x62d6,
    0x9339, 0x8318, 0xb37b, 0xa35a, 0xd3bd, 0xc39c, 0xf3ff, 0xe3de,
    0x2462, 0x3443, 0x0420, 0x1401, 0x64e6, 0x74c7, 0x44a4, 0x5485,
    0xa56a, 0xb54b, 0x8528, 0x9509, 0xe5ee, 0xf5cf, 0xc5ac, 0xd58d,
    0x3653, 0x2672, 0x1611, 0x0630, 0x76d7, 0x66f6, 0x5695, 0x46b4,
    0xb75b, 0xa77a, 0x9719, 0x8738, 0xf7df, 0xe7fe, 0xd79d, 0xc7bc,
    0x48c4, 0x58e5, 0x6886, 0x78a7, 0x0840, 0x1861, 0x2802, 0x3823,
    0xc9cc, 0xd9ed, 0xe98e, 0xf9af, 0x8948, 0x9969, 0xa90a, 0xb92b,
    0x5af5, 0x4ad4, 0x7ab7, 0x6a96, 0x1a71, 0x0a50, 0x3a33, 0x2a12,
    0xdbfd, 0xcbdc, 0xfbbf, 0xeb9e, 0x9b79, 0x8b58, 0xbb3b, 0xab1a,
    0x6ca6, 0x7c87, 0x4ce4, 0x5cc5, 0x2c22, 0x3c03, 0x0c60, 0x1c41,
    0xedae, 0xfd8f, 0xcdec, 0xddcd, 0xad2a, 0xbd0b, 0x8d68, 0x9d49,
    0x7e97, 0x6eb6, 0x5ed5, 0x4ef4, 0x3e13, 0x2e32, 0x1e51, 0x0e70,
    0xff9f, 0xefbe, 0xdfdd, 0xcffc, 0xbf1b, 0xaf3a, 0x9f59, 0x8f78,
    0x9188, 0x81a9, 0xb1ca, 0xa1eb, 0xd10c, 0xc12d, 0xf14e, 0xe16f,
    0x1080, 0x00a1, 0x30c2, 0x20e3, 0x5004, 0x4025, 0x7046, 0x6067,
    0x83b9, 0x9398, 0xa3fb, 0xb3da, 0xc33d, 0xd31c, 0xe37f, 0xf35e,
    0x02b1, 0x1290, 0x22f3, 0x32d2, 0x4235, 0x5214, 0x6277, 0x7256,
    0xb5ea, 0xa5cb, 0x95a8, 0x8589, 0xf56e, 0xe54f, 0xd52c, 0xc50d,
    0x34e2, 0x24c3, 0x14a0, 0x0481, 0x7466, 0x6447, 0x5424, 0x4405,
    0xa7db, 0xb7fa, 0x8799, 0x97b8, 0xe75f, 0xf77e, 0xc71d, 0xd73c,
    0x26d3, 0x36f2, 0x0691, 0x16b0, 0x6657, 0x7676, 0x4615, 0x5634,
    0xd94c, 0xc96d, 0xf90e, 0xe92f, 0x99c8, 0x89e9, 0xb98a, 0xa9ab,
    0x5844, 0x4865, 0x7806, 0x6827, 0x18c0, 0x08e1, 0x3882, 0x28a3,
    0xcb7d, 0xdb5c, 0xeb3f, 0xfb1e, 0x8bf9, 0x9bd8, 0xabbb, 0xbb9a,
    0x4a75, 0x5a54, 0x6a37, 0x7a16, 0x0af1, 0x1ad0, 0x2ab3, 0x3a92,
    0xfd2e, 0xed0f, 0xdd6c, 0xcd4d, 0xbdaa, 0xad8b, 0x9de8, 0x8dc9,
    0x7c26, 0x6c07, 0x5c64, 0x4c45, 0x3ca2, 0x2c83, 0x1ce0, 0x0cc1,
    0xef1f, 0xff3e, 0xcf5d, 0xdf7c, 0xaf9b, 0xbfba, 0x8fd9, 0x9ff8,
    0x6e17, 0x7e36, 0x4e55, 0x5e74, 0x2e93, 0x3eb2, 0x0ed1, 0x1ef0,
]
assert len(CRC_TAB) == 256


def crc16(data):
    crc = 0
    for b in data:
        crc = (CRC_TAB[((crc >> 8) ^ b) & 0xFF] ^ (crc << 8)) & 0xFFFF
    return crc


def frame(mid, payload=()):
    body = bytes([mid]) + bytes(payload)
    size = len(body) + 2
    crc = crc16(body)
    return bytes([0xFD, size & 0xFF, size >> 8]) + body + bytes([crc & 0xFF, crc >> 8, 0xDD])


def parse(path):
    """The header lines and the (time, direction, bytes) lines of a fixture file."""
    hdr, lines = [], []
    for raw in open(path).read().splitlines():
        if raw.startswith('#'):
            hdr.append(raw)
        elif raw.strip():
            t, d, *hexs = raw.split()
            lines.append((int(t), d, bytes(int(x, 16) for x in hexs)))
    return hdr, lines


def unframe(b):
    assert b[0] == 0xFD and b[-1] == 0xDD, b.hex()
    size = b[1] | b[2] << 8
    assert len(b) == size + 4, b.hex()
    body = b[3:3 + size - 2]
    assert crc16(body) == (b[-3] | b[-2] << 8), b.hex()
    return body[0], body[1:]


def round_trip_source():
    _, lines = parse(SRC)
    assert lines, 'the source fixture has no lines'
    for _, _, b in lines:
        mid, payload = unframe(b)
        assert frame(mid, payload) == b, b.hex()


# ---- the state of the earbuds, and the frames that carry it ----

BASE = dict(
    rev=9, left=64, right=61, case=82, wear_l=1, wear_r=1,
    mode=1, eq=3, lock=0, touch_l=2, touch_r=2, cyc_l=6, cyc_r=6,
    amb=2, anc=1, detect=0, tmo=1, bal=16, dtap=1, onebud=1,
    custom_on=0, custom_l=2, custom_r=2, tone=2, sidetone=0,
    fw=b'R190XXU0AWA1',
)


def with_(base, **kw):
    out = dict(base)
    out.update(kw)
    return out


def ext61(s):
    """The extended status payload of a Buds Pro (:526-690): 37 bytes, fewer on an old revision."""
    b = [0] * 37
    b[0] = s['rev']
    b[2], b[3] = s['left'], s['right']
    b[4] = 1
    b[6] = s['wear_l'] << 4 | s['wear_r']
    b[7] = s['case']
    b[9] = s['eq']
    b[10] = s['lock']
    b[11] = s['touch_l'] << 4 | s['touch_r']
    b[12] = s['mode']
    b[21] = s['cyc_l'] << 4 | s['cyc_r']
    b[23] = s['amb']
    b[24] = s['anc']
    b[26] = s['detect']
    b[27] = s['tmo']
    b[29] = s['bal']
    b[31] = s['dtap']
    b[32] = s['onebud']
    b[33] = s['custom_on']
    b[34] = s['custom_l'] << 4 | s['custom_r']
    b[35] = s['tone']
    b[36] = s['sidetone']
    if s['rev'] < 8:
        b = b[:32]  # the firmware sends no byte past the double tap
    return frame(0x61, b)


def push60(s):
    """The status push (:507-524): battery at 1 and 2, wear at 5, case at 6."""
    return frame(0x60, [0, s['left'], s['right'], 0, 0, s['wear_l'] << 4 | s['wear_r'], s['case'], 0])


def push68(s):
    """The firmware push: two bytes, then the 12 ASCII bytes of the version (`_parseFirmwareVersion`,
    galaxyBudsSocket.js :224-232: at least 14 payload bytes, the text is `slice(2, 14)`)."""
    return frame(0x68, [0, 0] + list(s['fw']))


def push77(s):
    return frame(0x77, [s['mode']])


REQ_STATUS = frame(0x61)
REQ_MANAGER_INFO = frame(0x88, [1, 1, 0x22])
# Not upstream: GalaxyBudsClient DEBUG_GET_ALL_DATA = 38 (591e7243), asked once after the manager info.
REQ_ALL_DATA = frame(0x26)


def header(model, name, note, extra=()):
    return [
        '# provenance: derived-upstream',
        '# upstream: galaxyBudsSocket.js :128-135, :142-232, :507-690, :715-889, galaxyBudsConfig.js :49-, c7d169b; values design/mock/index.html:515-522, ad7aa27',
        f'# model: {model}',
        '# address: 02:00:00:00:00:01',
        f'# name: {name}',
        *extra,
        f'# note: {note}',
    ]


PRO = 'Galaxy Buds Pro'
NAME = 'Galaxy Buds Pro'


def session(s, live=True, status=True, firmware=True):
    """The init exchange and what the earbuds push after it. `live` adds a status nobody asked for."""
    out = [(0, 'out', REQ_STATUS)]
    if status:
        out += [(40, 'in', ext61(s)), (41, 'out', REQ_MANAGER_INFO), (41, 'out', REQ_ALL_DATA)]
    out += [(900, 'in', push60(s))]
    if firmware:
        out += [(920, 'in', push68(s))]
    out += [(940, 'in', push77(s))]
    if status and live:
        out += [(960, 'in', ext61(s))]
    return out


# Extended status payloads recorded from real earbuds, for the models the Buds Pro layout above does
# not fit (G127, G128, G130). Only the bytes `ext61_of` names are changed.
RECORDED = {
    # SM-R510, revision 13: the frame of crates/dc-protocol/src/galaxy/messages/layouts/tests/recorded.rs
    # `recorded_galaxy_buds2_pro`, whose header names its source.
    'Galaxy Buds2 Pro': (
        '0d046464010033580001bf220001460146010000033500030010010101013203010101000cae0100030001000101',
        b'R510XXU0AWK2'),
    # No recording of a Buds3 FE is known. This is a Buds3 Pro's (SM-R630, revision 4: PairFree
    # 0ebba78 data/samsung/reports/SM-R630_R630XXU0AZG2.txt), which has the same layout
    # (dc-protocol models.rs `Layout::Later`).
    'Galaxy Buds3 FE': (
        '04085f00000110000000ff22020054015401030004bb000304100001010011020001000000000100000000000001010000000001000001010100000100',
        b'R420XXU0AYH1'),
    # SM-R640, revision 4: GalaxyBudsClient 9896f5e
    # GalaxyBudsClient.Tests/TestData/ExtendedStatusUpdate/Buds4Pro_rev4.bin
    'Galaxy Buds4 Pro': (
        '040d4659010111000000ff220100670167010700049a00020410000000001102000000000000000000000000000000000101000000ff01010000000c0001',
        b'R640XXU0AZB1'),
    # SM-R630, revision 4: PairFree 67877f4 data/samsung/reports/SM-R630_R630XXU0AZG2.txt.
    'Galaxy Buds3 Pro': (
        '04085f00000110000000ff22020054015401030004bb000304100001010011020001000000000100000000000001010000000001000001010100000100',
        b'R630XXU0AZG2'),
}
# The models with an own equalizer curve, which is asked for once (crates/dc-protocol/src/galaxy/messages/more.rs).
OWN_CURVE = ('Galaxy Buds3 Pro', 'Galaxy Buds4 Pro')


def curves(own):
    """The reply to 0x69: six curves of nine bands, the own one last (shu-vro/openbuds db6d2ca,
    re/vendors/samsung/PROTOCOL.md L174; PairFree 67877f4 docs/samsung/PROTOCOL.md L339-L340)."""
    return frame(0x69, [6, 9] + [0] * 45 + [g & 0xFF for g in own])


def ext61_of(model, s):
    """The recorded status of `model` with the mock's batteries (2, 3), wear (6), case (7), low latency
    (8), equalizer (9) and noise control mode (12) (`_parseExtendedStatusUpdate`, :582-624)."""
    b = list(bytes.fromhex(RECORDED[model][0]))
    b[2], b[3] = s['left'], s['right']
    b[6] = s['wear_l'] << 4 | s['wear_r']
    b[7] = s['case']
    b[8] = s.get('latency', 0)
    b[9] = s['eq']
    b[12] = s['mode']
    if 'siren' in s:
        b[53] = s['siren']  # Buds3 Pro only (openbuds L153)
    return frame(0x61, b)


def session_of(model, s, status=True):
    """`session` for a model of `RECORDED`. The Buds3 and later are not asked for 0x26: their reply is
    not decoded (crates/dc-protocol/src/galaxy/messages/all_data.rs)."""
    out = [(0, 'out', REQ_STATUS)]
    if status:
        out += [(40, 'in', ext61_of(model, s)), (41, 'out', REQ_MANAGER_INFO)]
        if model == 'Galaxy Buds2 Pro':
            out += [(41, 'out', REQ_ALL_DATA)]
        if model in OWN_CURVE:
            out += [(41, 'out', frame(0x69, []))]
        if 'curve' in s:
            out += [(60, 'in', curves(s['curve']))]
    out += [(900, 'in', push60(s)), (920, 'in', push68(with_(s, fw=RECORDED[model][1]))), (940, 'in', push77(s))]
    if status:
        out += [(960, 'in', ext61_of(model, s))]
    return out


def writing(s, mid, payload, answer=None):
    """A write at t = 1000 ms: the SET, then the 0x61 that asks for its report, then the ack.

    `answer` is the state the earbuds report next, or None if they never do.
    """
    out = [(1000, 'out', frame(mid, payload)), (1001, 'out', REQ_STATUS), (1040, 'in', frame(0x42, [mid]))]
    if answer is not None:
        if mid == 0x78:
            out += [(1050, 'in', push77(answer))]
        out += [(1060, 'in', ext61(answer))]
    return out


def render(hdr, lines):
    return '\n'.join(hdr) + '\n' + ''.join(f'{t} {d} {b.hex(" ")}\n' for t, d, b in lines)


def fixtures():
    out = {}
    b = BASE

    def add(name, note, s=None, lines=None, model=PRO, extra=(), called=NAME):
        s = s or b
        out[f'galaxy_mock_{name}_derived.txt'] = render(
            header(model, called, note, extra), lines if lines is not None else session(s))

    add('base', 'the mock default: Live, all read, both buds in the ear (mock :515-522)')
    add('snapshot', 'the reply to our 0x61 and the pushes; no status nobody asked for, so the settings are Snapshot',
        lines=session(b, live=False))
    add('one_case', 'right earbud in the case, lid open (m-gwear oneCase)', with_(b, wear_r=3))
    add('both_closed', 'both earbuds in the closed case (m-gwear bothClosed)', with_(b, wear_l=4, wear_r=4))
    add('idle', 'right earbud out of the ear and out of the case (m-gwear: Idle, "Out of the case, not worn")', with_(b, wear_r=2))
    add('bud_off', 'right earbud not reported: battery 0, wear Not connected (m-gwear budOff)', with_(b, right=0, wear_r=0))
    add('case_nr', 'case battery 0, which is not a reading (m-gwear caseNR)', with_(b, case=0))
    add('low_bud', 'left earbud at 12 % (m-gwear lowBud)', with_(b, left=12))
    add('firmware', 'revision 7: no byte for one earbud, custom ambient and sidetone (m-gread firmware)', with_(b, rev=7))
    add('noreply', 'no extended status: the pushes (battery, wear, firmware, noise control, ambient level, touch lock, touch and hold) arrive',
        lines=[(0, 'out', REQ_STATUS), (900, 'in', push60(b)), (920, 'in', push68(b)), (940, 'in', push77(b)),
               (960, 'in', frame(0x84, [b['amb']])), (980, 'in', frame(0x90, [b['lock']])),
               (1000, 'in', frame(0x92, [b['touch_l'], b['touch_r']]))])
    add('noreply2', 'no extended status and only the battery and wear push (m-gread noreply2)',
        lines=[(0, 'out', REQ_STATUS), (900, 'in', push60(b))])
    add('unrec', 'values outside our tables: mode 7, equalizer 9, wait 20, touch left 9, right wear 5 (UNREC, mock :936)',
        with_(b, mode=7, eq=9, tmo=20, touch_l=9, wear_r=5))
    add('invalid', 'values out of range: noise cancelling level 4, balance 40 (UNREC, mock :936)', with_(b, anc=4, bal=40))
    add('nofw', 'no firmware push (m-gread nofw)', lines=session(b, firmware=False))
    add('first_read', 'connected, our 0x61 sent and no answer yet (ruling 15)', lines=[(0, 'out', REQ_STATUS)])
    add('busy', 'another app holds the control channel: every open is busy (m-glink busy)', lines=[],
        extra=['# replay: busy'])
    # One right-hand mode only, so unticking it is a refused cycle (:1266).
    add('cycle_one', 'the right earbud cycles through noise cancelling only, so unticking it is refused',
        with_(b, cyc_r=4))

    # Ear detection (feature 3): an earbud comes out at t = 2000 ms (14:28:02 on the rig clock)
    # and is back in at t = 5000 ms, each told by the status push (0x60, wear at byte 5).
    def ear(name, note, out):
        add(name, note, lines=session(b) + [(2000, 'in', push60(out)), (5000, 'in', push60(b))])
    ear('ear_right', 'the right earbud comes out of the ear at 2 s (Idle) and goes back in at 5 s', with_(b, wear_r=2))
    ear('ear_left', 'the left earbud goes into the open case at 2 s and back in the ear at 5 s', with_(b, wear_l=3))
    ear('ear_both', 'both earbuds come out in one push at 2 s (Idle) and go back in at 5 s', with_(b, wear_l=2, wear_r=2))

    # A write that is confirmed: the ack, the push and the status that carry the new value.
    mode_amb = with_(b, mode=2)
    add('ambient', 'the user sets Ambient Sound and the earbuds confirm', lines=session(b) + writing(b, 0x78, [2], mode_amb))
    add('off', 'the user sets Off and the earbuds confirm', lines=session(b) + writing(b, 0x78, [0], with_(b, mode=0)))

    # A write that is never confirmed: the ack is all that comes back.
    writes = [
        ('mode', b, 0x78, [2]),
        ('anc', b, 0x83, [0]),
        ('amb', mode_amb, 0x84, [3]),
        ('detect', b, 0x7A, [1]),
        ('tmo', b, 0x7B, [2]),
        ('custom', b, 0x82, [1, 2, 2, 2]),
        ('sidetone', b, 0x8B, [1]),
        # No 'eq' write: the Buds Pro's presets are read-only (galaxy-rf-hotfix). 0x56 is Samsung's
        # RF test command, not the equalizer. The Buds2 Pro's 'eq' write is below.
        ('bal', b, 0x8F, [32]),
        ('touch', b, 0x92, [5, 2]),
        ('cycle', with_(b, cyc_r=7), 0x79, [1, 1, 1, 1, 1, 1]),
        ('lock', b, 0x90, [1]),
    ]
    for field, s, mid, payload in writes:
        add(f'write_{field}_never', f'a {field} write the earbuds acknowledge and never report',
            lines=session(s) + writing(s, mid, payload))
    # Find my earbuds: 0xA0 starts and 0xA1 stops, no payload (BudsLink a7fce99 galaxyBudsSocket.js
    # :889-899; GalaxyBudsClient 9896f5e SppMessageEnums.cs:190-191); the earbuds send 0xA1 when they
    # stop (GalaxyBudsClient SppMessageReceiver.cs:79-80) and nothing for a start.
    out_ = with_(b, wear_l=2, wear_r=2)
    start, stop = (1000, 'out', frame(0xA0, [])), (2000, 'out', frame(0xA1, []))
    add('find', 'find my earbuds: a start, then a stop the earbuds confirm',
        lines=session(out_) + [start, stop, (2500, 'in', frame(0xA1, []))])
    add('find_silent', 'find my earbuds: a start, then a stop the earbuds never confirm',
        lines=session(out_) + [start, stop])
    add('find_put_in', 'the left earbud goes into the ear at 14:28:03',
        lines=session(out_) + [(3000, 'in', push60(with_(out_, wear_l=1)))])
    # The earbuds report another balance than asked for.
    add('write_bal_other', 'a balance write answered with another balance (18 for 32)',
        lines=session(b) + writing(b, 0x8F, [32], with_(b, bal=18)))

    # Adaptive, low latency and the presets on the models that take them (mock GX_MODELS and the
    # galaxy-adaptive, galaxy-latency and galaxy-eq scenes).
    recorded = '# recorded: the 0x61 payload is a real one (gen_galaxy.py RECORDED) with the mock\'s values'

    def add_of(model, name, note, s, lines=None):
        add(name, note, lines=lines if lines is not None else session_of(model, s), model=model,
            extra=(recorded,), called=model)
    buds2, buds3, buds4 = 'Galaxy Buds2 Pro', 'Galaxy Buds3 FE', 'Galaxy Buds4 Pro'
    adaptive, latency = with_(b, mode=3), with_(b, latency=1)
    add_of(buds4, 'buds4pro', 'a model that takes Adaptive', b)
    add_of(buds4, 'buds4pro_adaptive', 'a model that takes Adaptive, set to it', adaptive)
    add_of(buds2, 'buds2pro', 'no Adaptive on this model; its presets and low latency can be set', b)
    add_of(buds2, 'buds2pro_latency', 'low latency on', latency)
    add_of(buds2, 'buds2pro_eq_unrec', 'an equalizer preset outside our table (9)', with_(b, eq=9))
    add_of(buds2, 'buds2pro_noreply', 'no extended status: only the pushes arrive', b,
           session_of(buds2, b, status=False))
    add_of(buds3, 'buds3fe', 'a model whose Adaptive is not confirmed', b)
    add_of(buds3, 'buds3fe_adaptive', 'a model whose Adaptive is not confirmed, set to it elsewhere', adaptive)
    buds3pro = 'Galaxy Buds3 Pro'
    own = with_(b, eq=6, curve=[4, 3, 1, 0, 0, 0, 1, 2, -3], siren=1)
    add_of(buds3pro, 'buds3pro', 'the settings only its own app shows; sirens are listened for', with_(b, siren=1))
    add_of(buds3pro, 'buds3pro_curve', 'the own equalizer curve is chosen', own)
    # The bands first, then the choice of the curve, then what the earbuds have (openbuds L193-L194).
    changed = [9] + [g & 0xFF for g in [10, 3, 1, 0, 0, 0, 1, 2, -3]]
    add_of(buds3pro, 'write_curve', 'the lowest band is dragged to its end and the earbuds say so', own,
           session_of(buds3pro, own) + [(1000, 'out', frame(0x89, changed)), (1000, 'out', frame(0x86, [6])),
                                        (1000, 'out', frame(0x69, [])), (1001, 'out', REQ_STATUS),
                                        (1040, 'in', curves([10, 3, 1, 0, 0, 0, 1, 2, -3]))])
    add_of(buds3pro, 'write_siren', 'siren detection is turned off after a yes', with_(b, siren=1),
           session_of(buds3pro, with_(b, siren=1)) + [(1000, 'out', frame(0xDE, [0])), (1001, 'out', REQ_STATUS),
                                                      (1040, 'in', frame(0x42, [0xDE, 0]))])
    for field, model, mid, payload in [
        ('adaptive', buds4, 0x78, [3]),
        ('eq', buds2, 0x86, [1]),
        ('latency', buds2, 0x85, [1]),
    ]:
        add_of(model, f'write_{field}_never', f'a {field} write the earbuds acknowledge and never report', b,
               session_of(model, b) + writing(b, mid, payload))
    return out


def main():
    round_trip_source()
    produced = fixtures()
    bad = []
    for name, text in sorted(produced.items()):
        path = os.path.join(HERE, name)
        if CHECK:
            if not os.path.exists(path) or open(path).read() != text:
                bad.append(name)
        else:
            with open(path, 'w') as f:
                f.write(text)
    if CHECK:
        committed = {f for f in os.listdir(HERE) if re.fullmatch(r'galaxy_mock_.*_derived\.txt', f)}
        stray = sorted(committed - set(produced))
        if bad or stray:
            print('differs from the generator:', ', '.join(bad), '| not generated:', ', '.join(stray))
            sys.exit(1)
        print(f'{len(produced)} Galaxy fixtures match the generator')
    else:
        print(f'wrote {len(produced)} fixtures')


if __name__ == '__main__':
    main()
