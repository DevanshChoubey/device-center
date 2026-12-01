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
  eq      click "Bass boost"                  -> 0x56 [01]
  bal     drag the slider to its end (32)     -> 0x8f [20]
  touch   click "Other (left action)"         -> 0x92 [05 02]
  cycle   tick the left earbud's "Off"        -> 0x79 [01 01 01 00 01 01]
  lock    flip "Lock the touchpad"            -> 0x90 [01]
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
        out += [(40, 'in', ext61(s)), (41, 'out', REQ_MANAGER_INFO)]
    out += [(900, 'in', push60(s))]
    if firmware:
        out += [(920, 'in', push68(s))]
    out += [(940, 'in', push77(s))]
    if status and live:
        out += [(960, 'in', ext61(s))]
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


# SYNTHETIC test scaffolding, not upstream behaviour and not observed: the session asks the device
# its status once after 60 s with no frame (dc-api `session::watchdog`; our addition, listed in
# docs/upstream-sync.md). The rig runs these recordings for minutes of virtual time, so each
# recording holds the probes a session sends over PROBE_HORIZON_MS. The request is upstream's 0x61
# (galaxyBudsSocket.js:postConnectInitialization, c7d169b). The reply is invented: the most recent
# extended status (0x61) of the recording itself, so the readings keep their values, the probe's
# debt is paid as a real reply pays it, and the readings read "read at the probe" (Snapshot). A
# recording with no extended status (no reply to ours) gets a 0x42 acknowledgement frame instead,
# which clears the silence timer and changes no reading. The recordings `base` and `snapshot` also
# get the acknowledgement: their screen tests state the freshness the mock prescribes at 14:30 and
# 14:32 (live pushes, "last read 2 min ago"), which a real status read at 14:29 would change. A
# recording with no lines (no session) gets no probes. The probe's behaviour is tested in the dc-api session tests
# (`galaxy/tests/silence.rs`), not by these lines.
SILENCE_MS = 60000
PROBE_HORIZON_MS = 900000


def with_probes(lines, status_reply=True):
    if not lines:
        return lines
    out, last, status = [], 0, frame(0x42, [0x61])

    def probe():
        return [(last, 'out', REQ_STATUS), (last, 'in', status)]

    for line in lines:
        if line[1] == 'in':
            while line[0] - last > SILENCE_MS:
                last += SILENCE_MS
                out += probe()
            last = line[0]
            if status_reply and line[2][3] == 0x61:
                status = line[2]
        out.append(line)
    while last + SILENCE_MS <= PROBE_HORIZON_MS:
        last += SILENCE_MS
        out += probe()
    return out


def render(hdr, lines, status_reply=True):
    return '\n'.join(hdr) + '\n' + ''.join(f'{t} {d} {b.hex(" ")}\n' for t, d, b in with_probes(lines, status_reply))


def fixtures():
    out = {}
    b = BASE

    def add(name, note, s=None, lines=None, model=PRO, extra=(), status_reply=None):
        s = s or b
        out[f'galaxy_mock_{name}_derived.txt'] = render(
            header(model, NAME, note, extra), lines if lines is not None else session(s),
            name not in ('base', 'snapshot') if status_reply is None else status_reply)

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
    add('unported', 'a Galaxy Buds2, whose protocol is not ported: the link carries nothing (m-gmodel buds2)',
        lines=[], model='Galaxy Buds2')
    add('busy', 'another app holds the control channel: every open is busy (m-glink busy)', lines=[],
        extra=['# replay: busy'])
    # One right-hand mode only, so unticking it is a refused cycle (:1266).
    add('cycle_one', 'the right earbud cycles through noise cancelling only, so unticking it is refused',
        with_(b, cyc_r=4))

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
        ('eq', b, 0x56, [1]),
        ('bal', b, 0x8F, [32]),
        ('touch', b, 0x92, [5, 2]),
        ('cycle', b, 0x79, [1, 1, 1, 0, 1, 1]),
        ('lock', b, 0x90, [1]),
    ]
    for field, s, mid, payload in writes:
        add(f'write_{field}_never', f'a {field} write the earbuds acknowledge and never report',
            lines=session(s) + writing(s, mid, payload))
    # The earbuds report another balance than asked for.
    add('write_bal_other', 'a balance write answered with another balance (18 for 32)',
        lines=session(b) + writing(b, 0x8F, [32], with_(b, bal=18)))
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
