#!/usr/bin/env python3
"""Masks a `pw-dump` capture so it can be committed as an `observed` test fixture.

    python3 -B -I scripts/mask_pw_dump.py RAW.json --note "WH-1000XM4, firmware 2.x, Ubuntu 26.04, LDAC" > OUT.json

Fails closed: only Bluetooth (bluez5) devices, their nodes and the PipeWire version are kept, and
only the keys named below. Every address becomes 02:00:00:00:00:NN (the same NN for the same
device, so a node still finds its device). Names, aliases, descriptions, serials and paths are
dropped. Before printing, the output is searched for anything that looks like an address and for
every name the raw capture held; if one is found nothing is printed and the exit code is 2.

Docs: docs/codec-capture.md.
"""

import argparse
import json
import re
import sys

DEVICE = "PipeWire:Interface:Device"
NODE = "PipeWire:Interface:Node"
CORE = "PipeWire:Interface:Core"

# `info.props` keys kept as they are. Anything else is dropped.
DEVICE_PROPS = {"device.api", "media.class", "object.id", "device.vendor.id", "device.product.id",
                "api.bluez5.profile", "api.bluez5.codec", "device.profile"}
NODE_PROPS = {"device.api", "media.class", "object.id", "device.id", "node.virtual",
              "bluez5.loopback", "api.bluez5.profile", "api.bluez5.codec", "api.bluez5.internal",
              "api.bluez5.a2dp-duplex", "card.profile.device", "device.intended-roles"}
# Kept with the address masked.
ADDRESS_PROPS = {"api.bluez5.address"}
NAME_PROPS = {"device.name", "node.name"}
# `info.params` kept, and the keys kept in each of their entries (values nested under them are
# kept whole, then searched like everything else).
PARAMS = {
    "Profile": {"index", "name", "description", "available", "priority", "classes", "save"},
    "EnumProfile": {"index", "name", "description", "available", "priority", "classes"},
    "Props": {"bluetoothAudioCodec", "bluetoothOffloadActive", "mute", "softMute", "params"},
    "PropInfo": {"id", "description", "type", "labels", "params"},
}
# Raw keys whose values are names a person may have chosen: none of them may reach the output.
NAME_LIKE = re.compile(r"(alias|description|nick|name|serial|path|string|host|user)", re.I)
# Two hex digits, then five more pairs, all with the same `:`, `_` or `-` between them.
ADDRESS = re.compile(r"(?<![0-9A-Fa-f])[0-9A-Fa-f]{2}([:_-])[0-9A-Fa-f]{2}(?:\1[0-9A-Fa-f]{2}){4}(?![0-9A-Fa-f])")
# A bluez object name: prefix, address, optional `.N`.
BLUEZ_NAME = re.compile(r"^([a-z0-9_]+)\.(.{17})(\.\d+)?$")
# Generic values that may appear as names without being anyone's (profile and port names).
NOT_PERSONAL = re.compile(r"^[a-z0-9_.:-]*$")


class Leak(Exception):
    """Something that looks personal would have been printed."""


def placeholder(n, sep=":"):
    return sep.join(["02", "00", "00", "00", "00", f"{n:02X}"])


class Masker:
    def __init__(self):
        self.addresses = {}

    def address(self, raw):
        key = re.sub(r"[:_-]", ":", raw).upper()
        if key not in self.addresses:
            self.addresses[key] = len(self.addresses) + 1
        return self.addresses[key]

    def name(self, raw):
        match = BLUEZ_NAME.match(raw)
        if not match or not ADDRESS.fullmatch(match.group(2)):
            prefix = re.match(r"^[a-z0-9_]*", raw).group(0)
            return f"{prefix}.masked"
        sep = match.group(2)[2]
        n = self.address(match.group(2))
        return f"{match.group(1)}.{placeholder(n, sep)}{match.group(3) or ''}"

    def props(self, raw, keep):
        out = {}
        for key, value in raw.items():
            if key in keep:
                out[key] = value
            elif key in ADDRESS_PROPS and isinstance(value, str) and ADDRESS.fullmatch(value):
                out[key] = placeholder(self.address(value))
            elif key in NAME_PROPS and isinstance(value, str):
                out[key] = self.name(value)
        return out

    def params(self, raw):
        out = {}
        for param, keep in PARAMS.items():
            entries = raw.get(param)
            if isinstance(entries, list):
                out[param] = [{k: v for k, v in e.items() if k in keep} if isinstance(e, dict) else {}
                              for e in entries]
        return out

    def object(self, raw, keep):
        info = raw.get("info") or {}
        return {
            "id": raw.get("id"),
            "type": raw.get("type"),
            "info": {"props": self.props(info.get("props") or {}, keep),
                     "params": self.params(info.get("params") or {})},
        }


def personal_names(objects, kept):
    """Every name-like string of the objects kept (`kept`: their ids) that is not a plain
    identifier, and the user and host names. Other objects (app streams, clients) are left out:
    nothing of theirs is printed, and their names can be ordinary words ("Playback") that the
    kept profile descriptions also hold."""
    found = set()

    def walk(value, key=""):
        if isinstance(value, dict):
            for k, v in value.items():
                walk(v, k)
        elif isinstance(value, list):
            for v in value:
                walk(v, key)
        elif isinstance(value, str) and NAME_LIKE.search(key) and len(value) >= 3:
            if not NOT_PERSONAL.match(value):
                found.add(value)

    for o in objects:
        if not isinstance(o, dict):
            continue
        info = o.get("info") or {}
        if o.get("type") in (DEVICE, NODE) and o.get("id") in kept:
            walk(info.get("props", {}))
        elif o.get("type") == CORE:
            walk(info.get("user-name"), "user")
            walk(info.get("host-name"), "host")
    return found


def check(text, names, allowed):
    for match in ADDRESS.finditer(text):
        if re.sub(r"[:_-]", ":", match.group(0)) not in allowed:
            raise Leak("an address")
    for name in names:
        if name in text:
            raise Leak("a name from the capture")


def mask(objects, note):
    if not isinstance(objects, list):
        raise ValueError("not a pw-dump capture (expected a JSON array)")
    m = Masker()
    devices = [o for o in objects if isinstance(o, dict) and o.get("type") == DEVICE
               and (o.get("info") or {}).get("props", {}).get("device.api") == "bluez5"]
    ids = {d.get("id") for d in devices}
    nodes = [o for o in objects if isinstance(o, dict) and o.get("type") == NODE
             and (o.get("info") or {}).get("props", {}).get("device.id") in ids]
    version = next((o.get("info", {}).get("version") for o in objects
                    if isinstance(o, dict) and o.get("type") == CORE), None)
    dump = [m.object(d, DEVICE_PROPS) for d in devices] + [m.object(n, NODE_PROPS) for n in nodes]
    out = {
        "provenance": f"observed: pw-dump of PipeWire {version} ({note}); masked with "
                      "scripts/mask_pw_dump.py: bluez5 devices and their nodes only, every address "
                      "replaced by 02:00:00:00:00:NN, names dropped.",
        "dump": dump,
    }
    text = json.dumps(out, indent=1, sort_keys=True)
    allowed = {placeholder(n) for n in m.addresses.values()}
    # Addresses: nowhere, the note included. Names: not in the dump (the note may name the model,
    # which is often also the headset's default name).
    check(text, set(), allowed)
    check(json.dumps(dump, sort_keys=True), personal_names(objects, {o["id"] for o in dump}), allowed)
    return text


def main(argv):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("raw", help="the file pw-dump wrote")
    parser.add_argument("--note", required=True,
                        help="headset model and firmware, OS, date, what was playing")
    args = parser.parse_args(argv)
    with open(args.raw, encoding="utf-8") as f:
        objects = json.load(f)
    try:
        text = mask(objects, args.note)
    except Leak as leak:
        print(f"not printed: the masked capture still holds {leak}; send the raw file to no one",
              file=sys.stderr)
        return 2
    print(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
