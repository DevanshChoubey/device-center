#!/usr/bin/env python3
"""Generates the XM4 mock-state fixtures (xm4_mock_*_derived.txt) in this directory.

Run from anywhere:
    python3 crates/dc-app/tests/fixtures/gen.py            # rewrite the fixtures
    python3 crates/dc-app/tests/fixtures/gen.py --check    # fail if a committed fixture differs

Derives from: crates/dc-api/tests/fixtures/xm4_settings_hosts_derived.txt (hand-derived from
BudsLink commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5) with the values of
design/mock/index.html:444-451 (see the HEADER below). The committed fixtures must equal this
script's output byte for byte.

Framing is written from upstream sonySocketBase.js (_encodeSonyMessage: 3e, type, seq, len u32 BE,
payload, checksum = sum of type..payload mod 256, 3c; _encodeAck: seq = 1 - seq), never from our
encoder. Sequence numbers are renumbered from the order of the lines (host and device each
alternate 0/1 over their data frames; an ack carries 1 - the seq of the frame it acks, in order).
The round trip of the unmodified source fixture is checked first, so the framer is validated
against the existing hand-derived frames.
"""
import sys, re

import os
HERE = os.path.dirname(os.path.abspath(__file__))
SRC = os.path.join(HERE, '..', '..', '..', 'dc-api', 'tests', 'fixtures', 'xm4_settings_hosts_derived.txt')
OUT = HERE
CHECK = '--check' in sys.argv[1:]

def parse(path):
    hdr, lines = [], []
    for raw in open(path).read().splitlines():
        if raw.startswith('#'):
            hdr.append(raw)
            continue
        if not raw.strip():
            continue
        t, d, *hexs = raw.split()
        b = bytes(int(x, 16) for x in hexs)
        assert b[0] == 0x3e and b[-1] == 0x3c
        typ, seq = b[1], b[2]
        n = int.from_bytes(b[3:7], 'big')
        payload = b[7:7 + n]
        assert len(b) == 7 + n + 2, raw
        assert (sum(b[1:7 + n]) & 0xff) == b[7 + n], raw
        lines.append(dict(t=int(t), dir=d, ack=(typ == 1), typ=typ, payload=bytes(payload), seq=seq))
    return hdr, lines

def frame(typ, seq, payload):
    body = bytes([typ, seq]) + len(payload).to_bytes(4, 'big') + bytes(payload)
    chk = sum(body) & 0xff
    allb = body + bytes([chk])
    assert not any(x in (0x3c, 0x3d, 0x3e) for x in allb), allb.hex()  # no escaping needed
    return bytes([0x3e]) + allb + bytes([0x3c])

def renumber(lines):
    hs = ds = 0
    host_unacked, dev_unacked = [], []
    out = []
    for l in lines:
        if l['dir'] == 'out' and not l['ack']:
            seq = hs; hs ^= 1; host_unacked.append(seq)
        elif l['dir'] == 'in' and not l['ack']:
            seq = ds; ds ^= 1; dev_unacked.append(seq)
        elif l['dir'] == 'in' and l['ack']:
            seq = 1 - host_unacked.pop(0)
        else:
            seq = 1 - dev_unacked.pop(0)
        out.append(dict(l, seq=seq))
    return out

def render(lines):
    return ''.join(f"{l['t']} {l['dir']} {frame(l['typ'], l['seq'], l['payload']).hex(' ')}\n" for l in lines)

def line(t, d, payload, typ=0x0c, ack=False):
    return dict(t=t, dir=d, ack=ack, typ=(1 if ack else typ), payload=bytes(payload), seq=0)

def din(t, payload, typ=0x0c): return line(t, 'in', payload, typ)
def hout(t, payload, typ=0x0c): return line(t, 'out', payload, typ)
def dack(t): return line(t, 'in', b'', ack=True)
def hack(t): return line(t, 'out', b'', ack=True)

hdr, src = parse(SRC)

# 0. the framer and the renumbering reproduce the checked-in fixture exactly.
again = render(renumber(src))
orig = ''.join(f"{l['t']} {l['dir']} " + ' '.join(x for x in raw.split()[2:]) + "\n"
               for raw, l in zip([r for r in open(SRC).read().splitlines() if r and not r.startswith('#')], src))
assert again == orig, "round trip failed"
print("round trip of the source fixture: ok", file=sys.stderr)

def find(lines, pred):
    idx = [i for i, l in enumerate(lines) if pred(l)]
    assert len(idx) == 1, idx
    return idx[0]

def base_lines(ntfy=True, level=72, charging=0):
    ls = [dict(l) for l in src]
    # equalizer reply 57 01 a1 06 <6 bands + 10>: Clear Bass 2 is band index 0 (upstream
    # configureWindow.js:257 labels index 0 'Bass' then 400, 1k, 2.5k, 6.3k, 16k; sonySocketV1.js
    # _parseEqualizer fills customBands[i] = payload[4 + i] - 10), then 2 3 0 -1 1 (400 Hz to 16 kHz).
    bands = [2, 2, 3, 0, -1, 1]
    i = find(ls, lambda l: l['dir'] == 'in' and l['payload'][:2] == b'\x57\x01')
    ls[i]['payload'] = bytes([0x57, 0x01, 0xa1, 0x06] + [b + 10 for b in bands])
    # noise-control reply 67 02 <on> <wnr/type> <code> 01 <voice> <level>: NC with the stored
    # ambient level 12 and focus on voice on (mock :448).
    i = find(ls, lambda l: l['dir'] == 'in' and l['payload'][:2] == b'\x67\x02')
    assert ls[i]['payload'] == bytes([0x67, 0x02, 0x01, 0x02, 0x02, 0x01, 0x00, 0x00])
    ls[i]['payload'] = bytes([0x67, 0x02, 0x01, 0x02, 0x02, 0x01, 0x01, 0x0c])
    # battery reply 11 00 <level> <status>
    i = find(ls, lambda l: l['dir'] == 'in' and l['payload'][:2] == b'\x11\x00')
    assert ls[i]['payload'] == bytes([0x11, 0x00, 0x48, 0x00])
    ls[i]['payload'] = bytes([0x11, 0x00, level, charging])
    # two paired hosts, both connected (mock :450 multipoint): the second host's connected byte
    # 00 becomes 01 (upstream _parseDeviceList: connected = status !== 0). Payload
    # 37 01 02 <addr 17> <conn> <len> <name> <addr 17> <conn> <len> <name> <trailing>.
    i = find(ls, lambda l: l['dir'] == 'in' and l['payload'][:2] == b'\x37\x01')
    p = bytearray(ls[i]['payload'])
    second_conn = 3 + 17 + 1 + 1 + p[3 + 17 + 1] + 17
    assert p[second_conn] == 0x00 and p[second_conn + 1] == 0x0a, p.hex()
    p[second_conn] = 0x01
    ls[i]['payload'] = bytes(p)
    # DSEE on (mock :450): the DSEE reply e7 02 00 <value>; the checked-in fixture answers off (00).
    i = find(ls, lambda l: l['dir'] == 'in' and l['payload'][:2] == b'\xe7\x02')
    assert ls[i]['payload'] == bytes([0xe7, 0x02, 0x00, 0x00])
    ls[i]['payload'] = bytes([0xe7, 0x02, 0x00, 0x01])
    last = ls[-1]['t']
    assert last == 260
    if ntfy:
        ls.append(din(last + 100, [0x13, 0x00, level, charging]))   # init + 100 ms
        ls.append(hack(last + 100))
    return ls

def check_ambient(payload):
    return payload

SET_AMBIENT_VOICE = [0x68, 0x02, 0x11, 0x02, 0x00, 0x01, 0x01, 0x0c]
REPLY_AMBIENT_VOICE = [0x67, 0x02, 0x01, 0x02, 0x00, 0x01, 0x01, 0x0c]
SET_OFF = [0x68, 0x02, 0x00, 0x02, 0x00, 0x01, 0x01, 0x0c]
REPLY_OFF = [0x67, 0x02, 0x00, 0x02, 0x00, 0x01, 0x01, 0x0c]
SET_AMBIENT_NOVOICE = [0x68, 0x02, 0x11, 0x02, 0x00, 0x01, 0x00, 0x0c]
REPLY_AMBIENT_NOVOICE = [0x67, 0x02, 0x01, 0x02, 0x00, 0x01, 0x00, 0x0c]
GET_NC = [0x66, 0x02]

# Sub-page writes (Task 18). The SET and GET payloads are the ones sonySocketV1.js builds in
# setAudioUpsampling, setEqualizer and setAutomaticPowerOff (+ _getAudioUpsampling, _getEqualizer,
# _getAutomaticPowerOff), c7d169b, computed by hand from those algorithms (the same bytes the
# hand-derived vectors of crates/dc-protocol/src/sony/v1.rs pin): SET DSEE off e8 02 00 00, GET e6 02;
# SET EQ bands 58 01 ff 06 <six bands + 10>, GET 56 01, reply 57 01 a0 06 <bands + 10>: not upstream's
# frame (it names the preset, which a real WH-1000XM4 drops) but the exchange mos9527 d9f7a61 records
# with that headset: no preset named, and the headset then reports Manual (a0);
# SET auto power off disabled f8 04 01 11 00, GET f6 04, reply f7 04 01 11 00.
SET_DSEE_OFF = [0xE8, 0x02, 0x00, 0x00]
GET_DSEE = [0xE6, 0x02]
GET_EQ = [0x56, 0x01]
def eq_set(bands): return [0x58, 0x01, 0xFF, 0x06] + [b + 10 for b in bands]
def eq_reply(bands, preset=0xA0): return [0x57, 0x01, preset, 0x06] + [b + 10 for b in bands]
# a preset SET (setEqualizerPreset): 58 01 <preset> 00; Bright is 0x10. The read-back reply reuses the base's Custom bands as a test choice, not as device behaviour: a real XM4 may report Bright's own curve
SET_EQ_BRIGHT = [0x58, 0x01, 0x10, 0x00]
# the mock's bands [Clear Bass, 400, 1k, 2.5k, 6.3k, 16k] = [2, 2, 3, 0, -1, 1] with one changed to 10
BANDS_400HZ_10 = [2, 10, 3, 0, -1, 1]
BANDS_BASS_10 = [10, 2, 3, 0, -1, 1]
SET_APO_OFF = [0xF8, 0x04, 0x01, 0x11, 0x00]
GET_APO = [0xF6, 0x04]
REPLY_APO_OFF = [0xF7, 0x04, 0x01, 0x11, 0x00]
SET_APO_ON = [0xF8, 0x04, 0x01, 0x10, 0x00]
REPLY_APO_ON = [0xF7, 0x04, 0x01, 0x10, 0x00]
# speak-to-chat: SET f8 05 01 <on>, GET f6 05, reply f7 05 01 <on> (setSpeakToChatEnabled, _parseSpeakToChatEnable)
SET_STC_ON = [0xF8, 0x05, 0x01, 0x01]
GET_STC = [0xF6, 0x05]
REPLY_STC_ON = [0xF7, 0x05, 0x01, 0x01]
# pause when taken off: SET f8 03 00 <on>, GET f6 03, reply f7 03 00 <on> (setPauseWhenTakenOff,
# _getPauseWhenTakenOff, _parsePauseWhenTakenOff; the same bytes as SET_PAUSE_OFF and RET_PAUSE_OFF of
# crates/dc-api/src/session/sony_v1/tests/settings.rs)
SET_PAUSE_OFF = [0xF8, 0x03, 0x00, 0x00]
GET_PAUSE = [0xF6, 0x03]
REPLY_PAUSE_OFF = [0xF7, 0x03, 0x00, 0x00]

def write(t, set_payload, reply_payload, delay, get_payload=GET_NC):
    """The click at t: SET, device ack, read-back GET, ack, and the reply `delay` ms after the SET."""
    ls = [hout(t, set_payload), dack(t + 10), hout(t + 10, get_payload), dack(t + 20)]
    if delay is not None:
        ls += [din(t + delay, reply_payload), hack(t + delay)]
    return ls

fixtures = {}
fixtures['base'] = (base_lines(), "base: live, battery 72 pushed by an NTFY 100 ms after the init exchange")
fixtures['snapshot'] = (base_lines(ntfy=False), "snapshot: the init exchange only; the battery stays a polled reading (no NTFY)")
fixtures['batt_charging'] = (base_lines(charging=1), "batt_charging: battery 72, status byte 01 (charging), in the init reply and the NTFY")
fixtures['batt_low'] = (base_lines(level=12), "batt_low: battery level 12 (0x0c), in the init reply and the NTFY")

# batt_unknown: no NTFY; the battery reply (and our ack of it) arrive at t = 600 s.
ls = base_lines(ntfy=False)
i = find(ls, lambda l: l['dir'] == 'in' and l['payload'][:2] == b'\x11\x00')
rep = ls.pop(i)
j = next(k for k in range(i, len(ls)) if ls[k]['dir'] == 'out' and ls[k]['ack'])
ack = ls.pop(j)
rep['t'] = 600000; ack['t'] = 600000
ls += [rep, ack]
fixtures['batt_unknown'] = (ls, "batt_unknown: no NTFY, and the battery reply is delayed to t = 600 s, so for the whole session the battery has not been reported")

fixtures['write_confirms'] = (base_lines() + write(1000, SET_AMBIENT_VOICE, REPLY_AMBIENT_VOICE, 450),
    "write_confirms: after the init exchange and the NTFY, the app writes Ambient (level 12, voice on) at t = 1000 ms and the device confirms in the read-back 450 ms later (mock :868-869)")
fixtures['write_slow'] = (base_lines() + write(1000, SET_AMBIENT_VOICE, REPLY_AMBIENT_VOICE, 2200),
    "write_slow: as write_confirms, with the read-back 2200 ms after the write (mock :868-869)")
fixtures['write_never'] = (base_lines() + write(1000, SET_AMBIENT_VOICE, None, None),
    "write_never: the device acknowledges the write and the read-back request but never reports the new mode (mock :868-869)")
fixtures['write_retry'] = (base_lines() + write(1000, SET_AMBIENT_VOICE, None, None)
    + write(40000, SET_AMBIENT_VOICE, REPLY_AMBIENT_VOICE, 450),
    "write_retry: as write_never (the first write at t = 1000 ms is never confirmed); the user's 'Try again' sends the same write once more at t = 40000 ms (more than 30 s after the first read-back's 5 s window, so the session has forgotten the reply it never got) and the device confirms it 450 ms later")
fixtures['write_retry_soon'] = (base_lines() + write(1000, SET_AMBIENT_VOICE, None, None)
    + write(7000, SET_AMBIENT_VOICE, REPLY_AMBIENT_VOICE, 450),
    "write_retry_soon: as write_retry, but the user's 'Try again' comes at t = 7000 ms, inside the 35 s the session still owes the first read-back's reply: the device's one reply pays that debt and is not the retry's answer, so the retry ends not confirmed too")
fixtures['off'] = (base_lines() + write(1000, SET_OFF, REPLY_OFF, 450),
    "off: as write_confirms for Off (level 12 and voice on kept; Off keeps the level, at least 1)")
fixtures['voice_pending'] = (base_lines() + write(1000, SET_AMBIENT_VOICE, REPLY_AMBIENT_VOICE, 450)
    + write(2000, SET_AMBIENT_NOVOICE, REPLY_AMBIENT_NOVOICE, 2200),
    "voice_pending: Ambient written at t = 1000 ms and confirmed 450 ms later; then focus on voice switched off at t = 2000 ms, with its read-back 2200 ms later")

fixtures['write_dsee_never'] = (base_lines() + write(1000, SET_DSEE_OFF, None, None, GET_DSEE),
    "write_dsee_never: the app turns DSEE off at t = 1000 ms; the device acknowledges the write and the read-back request but never reports the new value")
fixtures['write_eq_400hz'] = (base_lines() + write(1000, eq_set(BANDS_400HZ_10), eq_reply(BANDS_400HZ_10), 450, GET_EQ),
    "write_eq_400hz: the 400 Hz band (index 1) is set to 10 at t = 1000 ms, the other five bands as the base has them, with no preset named; the device confirms, as Manual (a0), in the read-back 450 ms later")
fixtures['write_eq_bass'] = (base_lines() + write(1000, eq_set(BANDS_BASS_10), eq_reply(BANDS_BASS_10), 450, GET_EQ),
    "write_eq_bass: Clear Bass (index 0) is set to 10 at t = 1000 ms, the other five bands as the base has them, with no preset named; the device confirms, as Manual (a0), in the read-back 450 ms later")
fixtures['write_eq_preset'] = (base_lines() + write(1000, SET_EQ_BRIGHT, eq_reply([2, 2, 3, 0, -1, 1], 0x10), 450, GET_EQ),
    "write_eq_preset: the preset Bright (10) is chosen at t = 1000 ms; the device confirms in the read-back 450 ms later (the reply shape, preset then six bands, follows _parseEqualizer; its bands are the base's, a test choice)")
fixtures['write_auto_off'] = (base_lines() + write(1000, SET_APO_OFF, REPLY_APO_OFF, 450, GET_APO)
    + write(3000, SET_APO_ON, REPLY_APO_ON, 450, GET_APO),
    "write_auto_off: auto power off is turned off at t = 1000 ms and the device confirms in the read-back 450 ms later; turned on again (when taken off) at t = 3000 ms, confirmed 450 ms later")
fixtures['write_speak_to_chat'] = (base_lines() + write(1000, SET_STC_ON, REPLY_STC_ON, 450, GET_STC),
    "write_speak_to_chat: speak-to-chat is turned on at t = 1000 ms and the device confirms in the read-back 450 ms later")
fixtures['write_pause'] = (base_lines() + write(1000, SET_PAUSE_OFF, REPLY_PAUSE_OFF, 450, GET_PAUSE),
    "write_pause: pause when taken off is turned off at t = 1000 ms and the device confirms in the read-back 450 ms later")
fixtures['write_pause_never'] = (base_lines() + write(1000, SET_PAUSE_OFF, None, None, GET_PAUSE),
    "write_pause_never: pause when taken off is turned off at t = 1000 ms; the device acknowledges the write and the read-back request but never reports the new value")

# Sound presets (docs/sound-presets.md). Every request and reply is of a shape above: a preset is chosen
# with 58 01 <preset> 00, bands go out as 58 01 ff 06 and are reported as Manual (mos9527 d9f7a61). What is
# in Manual is made up; that it is reported when Manual is chosen follows the same commit ("the preset on
# its own ... answered with that preset's curve"). The times are the app's: 3 s after the confirmation it
# chooses Manual again.
IN_MANUAL = [3, 1, 0, 0, 2, 1]
VOICES = [-3, -1, 0, 0, -1, -3]
CUSTOM_1 = [2, 2, 3, 0, -1, 1]
def choose(t, preset, bands): return write(t, [0x58, 0x01, preset, 0x00], eq_reply(bands, preset), 450, GET_EQ)
def bands_out(t, bands): return write(t, eq_set(bands), eq_reply(bands), 450, GET_EQ)
STORED = base_lines() + choose(1000, 0xA0, IN_MANUAL) + bands_out(2000, VOICES) + choose(5450, 0xA0, VOICES)
fixtures['sound_preset'] = (STORED + bands_out(10000, IN_MANUAL) + choose(13450, 0xA0, IN_MANUAL)
    + choose(13900, 0xA1, CUSTOM_1),
    "sound_preset: Manual is chosen (1000 ms), Voices is stored in it (2000 ms) and is there when Manual is loaded again (5450 ms); then the old bands are put back (10000 ms), loaded again, and Custom 1 is chosen again (13900 ms)")
fixtures['sound_preset_not_kept'] = (base_lines() + choose(1000, 0xA0, IN_MANUAL) + bands_out(2000, VOICES)
    + choose(5450, 0xA0, IN_MANUAL),
    "sound_preset_not_kept: as sound_preset, but Manual has its old bands when it is loaded again: what marconvcm/sony-device-center issue 81 (read 2026-12-24) says a WH-1000XM4 did with bands it had confirmed")

# For `dcx sound-preset` (crates/dc-cli/tests/sound_preset.rs), which starts anew for each command: Manual
# is in use from the start, with these bands. No battery push: `dcx` may send its first request before it.
def in_manual(bands):
    ls = base_lines(ntfy=False)
    ls[find(ls, lambda l: l['dir'] == 'in' and l['payload'][:2] == b'\x57\x01')]['payload'] = bytes(eq_reply(bands))
    return ls
fixtures['dcx_preset_open'] = (base_lines(ntfy=False) + choose(1000, 0xA0, IN_MANUAL),
    "dcx_preset_open: Custom 1 is in use; Manual is chosen (1000 ms)")
fixtures['dcx_preset_store'] = (in_manual(IN_MANUAL) + bands_out(1000, VOICES) + choose(4450, 0xA0, VOICES),
    "dcx_preset_store: Manual is in use; Voices is stored in it (1000 ms) and is there when Manual is loaded again")
fixtures['dcx_preset_store_not_kept'] = (in_manual(IN_MANUAL) + bands_out(1000, VOICES) + choose(4450, 0xA0, IN_MANUAL),
    "dcx_preset_store_not_kept: as dcx_preset_store, but Manual has its old bands when it is loaded again (sony-device-center issue 81)")
fixtures['dcx_preset_undo'] = (in_manual(VOICES) + bands_out(1000, IN_MANUAL) + choose(4450, 0xA0, IN_MANUAL)
    + choose(4900, 0xA1, CUSTOM_1),
    "dcx_preset_undo: Manual is in use with Voices; the old bands are put back (1000 ms) and loaded again, then Custom 1 is chosen")

GET_BATTERY = [0x10, 0x00]  # sonySocketV1.js:_getCurrentState, c7d169b
# The silence check's own states (dc-api `session::watchdog`): the one probe goes out 60 s after
# the last frame (the base's battery push at 360 ms) and nothing answers it, so the device is not
# answering from 65.36 s (`silent`); or a battery push (as the base's, the same level) arrives at
# 90.36 s and clears it (`silent_heard`). They hold no other probes: one probe per silence period.
fixtures['silent'] = (base_lines() + [hout(60360, GET_BATTERY)],
    "silent: the probe sent 60 s after the last frame (360 ms) is not answered; the device is judged not answering at 65.36 s")
fixtures['silent_heard'] = (base_lines() + [hout(60360, GET_BATTERY), din(90360, [0x13, 0x00, 72, 0]), hack(90360)],
    "silent_heard: as silent, and a battery push arrives at 90.36 s: the first frame after the silence")
NO_PROBES = ('silent', 'silent_heard')

HEADER = """# provenance: derived-upstream
# upstream: BudsLink sonySocketV1.js (sendInit, _requestDeviceInfoSupportFunctions, _getCurrentState, _parseBatteryStatus, _parseEqualizer, _parseAmbientSoundControl, setAmbientSoundControl, handleMessageType1) and sonySocketBase.js (_encodeSonyMessage, _encodeAck, _sendAndWaitAck, _parseData, waitForResponse), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5; equalizer band order from sonySocketV1.js:_parseEqualizer (customBands[i] = payload[4 + i] - 10) and the band labels at src/preferences/devices/sony/configureWindow.js:257 (Bass, 400, 1k, 2.5k, 6.3k, 16k), same commit
# model: WH-1000XM4
# address: 02:00:00:00:00:01
# name: Studio Cans
# values: values from design/mock/index.html:444-451 (the xm4 device): battery 72 (:447), mode Noise Cancelling with ambient level 12 and focus on voice on (:448), equalizer Custom with Clear Bass 2 and 400 Hz to 16 kHz bands 2 3 0 -1 1 (:449; Custom is preset code a1, Custom1), DSEE on, speak-to-chat off, auto power off when taken off, two connected hosts (:450; the second host's connected byte is changed from 00 to 01), firmware 2.5.0 (:451). Clear Bass is band index 0 (upstream pins it as the 'Bass' slider, configureWindow.js:257); the 400 Hz to 16 kHz bands are indices 1 to 5.
# frames: frames computed by hand from the upstream framing algorithm (sonySocketBase.js _encodeSonyMessage: 3e, type, seq, length as 4 bytes, payload, checksum = sum of type to payload mod 256, 3c; _encodeAck: seq = 1 - seq) with a small independent script that does not use our encoder; every changed frame's checksum is recomputed; the script first reproduced all frames of xm4_settings_hosts_derived.txt exactly. Device and host sequence numbers alternate 0/1 over their data frames in line order; an ack carries 1 - the sequence of the frame it acks.
# source: starts from crates/dc-api/tests/fixtures/xm4_settings_hosts_derived.txt (the init exchange; DSEE off there, auto power off when taken off, speak-to-chat off, two paired hosts with made-up addresses 02:00:00:aa:00:01 and :02), with the equalizer reply, the noise-control reply, the DSEE reply and the host list changed to the mock's values
# note: times are milliseconds from the link's open; the init exchange ends at 260 ms. The rig clock starts at 14:28:00Z when the link opens, so t = 1000 ms is 14:28:01. Battery pushes are NTFY frames (opcode 0x13).
"""

# SYNTHETIC test scaffolding, not upstream behaviour and not observed: the session asks the device
# its status once after 60 s with no frame (dc-api `session::watchdog`; our addition, listed in
# docs/upstream-sync.md). The rig runs these recordings for minutes of virtual time, so each
# recording holds the probes a session sends over PROBE_HORIZON_MS. The request is upstream's
# battery GET (10 00, sonySocketV1.js:_getCurrentState, c7d169b). The reply is invented: the
# device's ACK and no battery reply, because a Sony battery reply carries a level and the variants
# differ in theirs (low, unknown, charging); an ACK is a frame (it clears the silence timer) and
# changes no reading, so the screens these fixtures drive keep the freshness they were made to
# show. The probe's real reply is tested in the dc-api session tests (`tests/silence.rs`).
SILENCE_MS = 60000
PROBE_HORIZON_MS = 900000

def with_probes(ls):
    out, last = [], 0
    def probe(t):
        return [hout(t, GET_BATTERY), dack(t)]
    for l in ls:
        if l['dir'] == 'in':
            while l['t'] - last > SILENCE_MS:
                last += SILENCE_MS
                out += probe(last)
            last = l['t']
        out.append(l)
    while last + SILENCE_MS <= PROBE_HORIZON_MS:
        last += SILENCE_MS
        out += probe(last)
    return out

bad = False
for name, (ls, what) in fixtures.items():
    ls = renumber(ls if name in NO_PROBES else with_probes(ls))
    text = HEADER + f"# variant: {what}\n" + render(ls)
    path = f"{OUT}/xm4_mock_{name}_derived.txt"
    if CHECK:
        if open(path).read() != text:
            print(f"DIFFERS: {path}", file=sys.stderr)
            bad = True
    else:
        open(path, 'w').write(text)
        print(name, len(ls), file=sys.stderr)
if CHECK:
    sys.exit(1 if bad else 0)
