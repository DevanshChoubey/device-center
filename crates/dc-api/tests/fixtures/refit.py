#!/usr/bin/env python3
"""Drops from a Sony session fixture every exchange the wire guard turns off, and renumbers it.

    python3 crates/dc-api/tests/fixtures/refit.py v1 xm4_init_derived.txt ...
    python3 crates/dc-api/tests/fixtures/refit.py v2 xm5_init_derived.txt ...
    python3 crates/dc-api/tests/fixtures/refit.py --rust v2 ../../src/session/sony_v1/tests/v2/streams.rs

`--rust` refits every recording that is a string constant of a Rust file (`"# provenance: ..."`).

Why: `dc-protocol` `sony/guard.rs` refuses a command with no agreeing second source, so the
session no longer sends it and the device is never asked. The disabled commands are read from the
"Disabled" table of `docs/sony-id-audit.md`, not from our encoder. For each disabled request the
script removes our command, the device's ack of it, the device's reply (the frame whose opcode is
the request's opcode + 1 and whose sub-id matches), and our ack of that reply. Sequence numbers
then alternate again from the order of the lines (host and device each alternate 0/1 over their
data frames; an ack carries 1 - the seq of the frame it acks, in order), and checksums are
recomputed from upstream's algorithm (sonySocketBase.js `_encodeSonyMessage`: `3e`, type, seq,
length u32 BE, payload, checksum = sum of type..payload mod 256, `3c`; the body bytes `3c 3d 3e`
are escaped as `3d` followed by the byte with bit 4 cleared). The unmodified fixture is
round-tripped first, so the framer is checked against the existing hand-derived frames.
Times of the remaining lines are left as they were.
"""
import os
import re
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
AUDIT = os.path.join(HERE, '..', '..', '..', '..', 'docs', 'sony-id-audit.md')
KIND = {'C1': 0x0c, 'C2': 0x0e}
# The opcodes of the state reads of a v2 init (battery, equalizer, noise control).
STATE_OPCODES = {0x22, 0x2a, 0x56, 0x66}


def disabled(dialect):
    out = set()
    text = open(AUDIT).read()
    section = text.split('## Disabled', 1)[1].split('\n## ', 1)[0]
    for row in section.splitlines():
        cells = [c.strip() for c in row.strip().strip('|').split('|')]
        if len(cells) >= 4 and cells[0] == dialect and cells[1] in KIND:
            out.add((KIND[cells[1]], int(cells[2], 16), int(cells[3], 16)))
    return out


def unescape(body):
    out, i = [], 0
    while i < len(body):
        if body[i] == 0x3d:
            out.append(body[i + 1] | 0x10)
            i += 2
        else:
            out.append(body[i])
            i += 1
    return bytes(out)


def escape(raw):
    out = bytearray()
    for b in raw:
        if b in (0x3c, 0x3d, 0x3e):
            out += bytes([0x3d, b & 0xef])
        else:
            out.append(b)
    return bytes(out)


def parse(text):
    hdr, lines = [], []
    for raw in text.splitlines():
        if raw.startswith('#'):
            hdr.append(raw)
            continue
        if not raw.strip():
            continue
        t, d, *hexs = raw.split()
        b = bytes(int(x, 16) for x in hexs)
        assert b[0] == 0x3e and b[-1] == 0x3c
        body = unescape(b[1:-1])
        typ, seq = body[0], body[1]
        n = int.from_bytes(body[2:6], 'big')
        payload = body[6:6 + n]
        assert len(body) == 6 + n + 1, raw
        assert (sum(body[:6 + n]) & 0xff) == body[6 + n], raw
        lines.append(dict(t=int(t), dir=d, ack=(typ == 1), typ=typ, payload=bytes(payload), seq=seq))
    return hdr, lines


def frame(typ, seq, payload):
    body = bytes([typ, seq]) + len(payload).to_bytes(4, 'big') + bytes(payload)
    return bytes([0x3e]) + escape(body + bytes([sum(body) & 0xff])) + bytes([0x3c])


def renumber(lines):
    hs = ds = 0
    host_unacked, dev_unacked, out = [], [], []
    for l in lines:
        if l['dir'] == 'out' and not l['ack']:
            seq = hs
            hs ^= 1
            host_unacked.append(seq)
        elif l['dir'] == 'in' and not l['ack']:
            seq = ds
            ds ^= 1
            dev_unacked.append(seq)
        elif l['dir'] == 'in' and l['ack']:
            seq = 1 - host_unacked.pop(0)
        else:
            seq = 1 - dev_unacked.pop(0)
        out.append(dict(l, seq=seq))
    return out


def render(lines):
    return ''.join(f"{l['t']} {l['dir']} {frame(l['typ'], l['seq'], l['payload']).hex(' ')}\n" for l in lines)


def raw_lines(text):
    return [r for r in text.splitlines() if r.strip() and not r.startswith('#')]


def refit(text, dialect, name):
    hdr, lines = parse(text)
    again = render(renumber(lines))
    orig = ''.join(f"{r.split()[0]} {r.split()[1]} {' '.join(r.split()[2:])}\n" for r in raw_lines(text))
    assert again == orig, f"{name}: round trip failed"
    off = disabled(dialect)
    drop = set()
    host_cmds = [i for i, l in enumerate(lines) if l['dir'] == 'out' and not l['ack']]
    dev_cmds = [i for i, l in enumerate(lines) if l['dir'] == 'in' and not l['ack']]
    dev_acks = [i for i, l in enumerate(lines) if l['dir'] == 'in' and l['ack']]
    host_acks = [i for i, l in enumerate(lines) if l['dir'] == 'out' and l['ack']]
    removed = []
    for n, i in enumerate(host_cmds):
        l = lines[i]
        key = (l['typ'], l['payload'][0], l['payload'][1] if len(l['payload']) > 1 else None)
        if key not in off:
            continue
        removed.append(key)
        drop.add(i)
        drop.add(dev_acks[n])  # FIFO: the n-th ack of ours is for our n-th command
        for m, j in enumerate(dev_cmds):
            d = lines[j]
            if j > i and d['payload'][0] == key[1] + 1 and d['payload'][1:2] == bytes([key[2]]):
                drop.add(j)
                drop.add(host_acks[m])
                break
    # Pipelined reads: the session sends the next request on the ack of the one before, so the
    # reply to the request before a removed one arrives after the next request that stays. Move
    # that reply and our ack of it behind the next kept request.
    move = {}
    for i in sorted(d for d in drop if lines[d]['dir'] == 'out' and not lines[d]['ack']):
        if i == 0 or i + 2 >= len(lines):
            continue
        prev, a, b = lines[i - 1], lines[i + 1], lines[i + 2]
        if (prev['dir'] == 'in' and prev['ack'] and a['dir'] == 'in' and not a['ack']
                and b['dir'] == 'out' and b['ack'] and i + 1 not in drop and i + 2 not in drop):
            nxt = next((j for j in range(i + 3, len(lines))
                        if lines[j]['dir'] == 'out' and not lines[j]['ack'] and j not in drop), None)
            # Only inside one batch: the session waits for the replies of the state reads (battery,
            # equalizer, noise control) before it starts the settings reads.
            if nxt is not None and (lines[i]['payload'][0] in STATE_OPCODES) == (lines[nxt]['payload'][0] in STATE_OPCODES):
                move.setdefault(nxt, []).extend([i + 1, i + 2])
    moved = {j for v in move.values() for j in v}
    kept = []
    for k, l in enumerate(lines):
        if k in drop or k in moved:
            continue
        kept.append(l)
        for j in move.get(k, []):
            kept.append(lines[j])
    note = '# wire-safety: removed the exchange for ' + ', '.join(
        f"{'C1' if t == 0x0c else 'C2'} {o:02x}/{s:02x}" for t, o, s in removed
    ) + ' (turned off by the wire guard, docs/sony-id-audit.md)' + '; sequence numbers and checksums recomputed by refit.py'
    if not removed:
        print(f'{name}: nothing to remove', file=sys.stderr)
        return text
    print(f'{name}: removed {len(removed)} exchange(s)', file=sys.stderr)
    hdr = [h for h in hdr if not h.startswith('# wire-safety:')] + [note]
    return '\n'.join(hdr) + '\n' + render(renumber(kept))


# A recording in Rust source: `const NAME: &str = "# provenance...\n\` up to the closing `";`.
RUST = re.compile(r'const (\w+): &str = "(# provenance[^"]*)"')


def refit_rust(source, dialect):
    def one(m):
        text = refit(m[2].replace('\\n\\\n', '\n').replace('\\n', '\n'), dialect, m[1])
        body = text.rstrip('\n').replace('\n', '\\n\\\n') + '\\n'
        return f'const {m[1]}: &str = "{body}"'
    return RUST.sub(one, source)


def main():
    args = sys.argv[1:]
    rust = '--rust' in args
    dialect, *names = [a for a in args if a != '--rust']
    for name in names:
        path = name if os.path.isabs(name) else os.path.join(HERE, name)
        text = open(path).read()
        out = refit_rust(text, dialect) if rust else refit(text, dialect, name)
        if out != text:
            open(path, 'w').write(out)


if __name__ == '__main__':
    main()
