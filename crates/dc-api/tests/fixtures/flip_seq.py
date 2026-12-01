#!/usr/bin/env python3
"""Flips the sequence number of every frame script line in Rust test sources, and recomputes the
checksums.

    python3 flip_seq.py FILE [FIRST-LAST]

Used with `refit.py`: when a fixture lost an odd number of exchanges, the frames that a test
appends after it (written for the old numbering) alternate from the other side. A frame line is
`<ms> in|out 3e .. 3c` inside a string. The framing is upstream's (sonySocketBase.js
`_encodeSonyMessage`): checksum = sum of type..payload mod 256, body bytes `3c 3d 3e` escaped as
`3d` and the byte with bit 4 cleared. The line range is 1-based and inclusive.
"""
import re
import sys

PAT = re.compile(r'((?:\d+ (?:in|out) )?)(3e(?: [0-9a-f]{2}){6,} 3c)')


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
        out += bytes([0x3d, b & 0xef]) if b in (0x3c, 0x3d, 0x3e) else bytes([b])
    return bytes(out)


def flip(match):
    b = bytes(int(x, 16) for x in match.group(2).split())
    body = unescape(b[1:-1])
    n = int.from_bytes(body[2:6], 'big')
    assert len(body) == 6 + n + 1 and sum(body[:6 + n]) & 0xff == body[6 + n], match.group(0)
    new = bytes([body[0], body[1] ^ 1]) + body[2:6 + n]
    new += bytes([sum(new) & 0xff])
    return match.group(1) + bytes([0x3e]).hex() + ' ' + ' '.join(f'{x:02x}' for x in escape(new)) + ' 3c'


def main():
    path = sys.argv[1]
    first, last = 1, 10 ** 9
    if len(sys.argv) > 2:
        a, b = sys.argv[2].split('-')
        first, last = int(a), int(b)
    lines = open(path).read().split('\n')
    count = 0
    for i in range(first - 1, min(last, len(lines))):
        new, n = PAT.subn(flip, lines[i])
        lines[i] = new
        count += n
    open(path, 'w').write('\n'.join(lines))
    print(f'{path}: flipped {count} frame(s)', file=sys.stderr)


if __name__ == '__main__':
    main()
