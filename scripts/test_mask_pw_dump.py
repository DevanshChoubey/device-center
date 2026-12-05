#!/usr/bin/env python3
"""Tests for scripts/mask_pw_dump.py, on made-up captures only. Run: python3 -B -I scripts/test_mask_pw_dump.py"""

import copy
import importlib.util
import json
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("mask_pw_dump", HERE / "mask_pw_dump.py")
mp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mp)

# Made up: a locally administered address and a name nobody has.
ADDR = "AA:BB:CC:11:22:33"
UNDER = ADDR.replace(":", "_")
NAME = "Quill's Headphones"

RAW = [
    {"id": 0, "type": "PipeWire:Interface:Core",
     "info": {"version": "1.6.2", "user-name": "quill", "host-name": "quill-laptop",
              "props": {"core.name": "pipewire-0"}}},
    {"id": 40, "type": "PipeWire:Interface:Client",
     "info": {"props": {"application.name": "Quill's Player", "pipewire.access.portal.app_id": "x"}}},
    {"id": 50, "type": "PipeWire:Interface:Device",
     "info": {"props": {"device.api": "alsa", "device.description": "Built-in Audio"}}},
    {"id": 134, "type": "PipeWire:Interface:Device",
     "info": {"props": {"device.api": "bluez5", "api.bluez5.address": ADDR,
                        "device.name": f"bluez_card.{UNDER}", "device.alias": NAME,
                        "device.description": NAME, "api.bluez5.path": f"/org/bluez/hci0/dev_{UNDER}",
                        "object.path": f"bluez5:{ADDR}", "device.serial": "SN123456789",
                        "media.class": "Audio/Device", "object.id": 134,
                        "device.product.id": "0x0d58", "device.vendor.id": "bluetooth:054c"},
              "params": {
                  "Profile": [{"index": 131076, "name": "a2dp-sink", "available": "yes",
                               "description": "High Fidelity Playback (A2DP Sink, codec LDAC)"}],
                  "EnumProfile": [{"index": 0, "name": "off"},
                                  {"index": 131074, "name": "a2dp-sink-aac"},
                                  {"index": 131076, "name": "a2dp-sink"}],
                  "Props": [{"bluetoothAudioCodec": 7, "params": ["bluez5.disable-dummy-call", False]}],
                  "Route": [{"name": "headset-output", "description": NAME}],
              }}},
    {"id": 126, "type": "PipeWire:Interface:Node",
     "info": {"props": {"device.id": 134, "media.class": "Audio/Sink",
                        "node.name": f"bluez_output.{ADDR}", "node.description": NAME,
                        "node.nick": NAME, "api.bluez5.codec": "ldac",
                        "api.bluez5.profile": "a2dp-sink", "api.bluez5.address": ADDR,
                        "api.bluez5.transport": "12"},
              "params": {"Props": [{"mute": False, "softMute": False}]}}},
    {"id": 144, "type": "PipeWire:Interface:Node",
     "info": {"props": {"device.id": 134, "media.class": "Audio/Sink/Internal",
                        "node.name": f"bluez_output.{UNDER}.1"}}},
    {"id": 70, "type": "PipeWire:Interface:Node",
     "info": {"props": {"device.id": 50, "node.name": "alsa_output.pci", "media.class": "Audio/Sink"}}},
]


def masked(raw=None):
    return json.loads(mp.mask(copy.deepcopy(RAW if raw is None else raw), "made up, 2026-12-06"))


class Mask(unittest.TestCase):
    def test_only_the_bluetooth_device_and_its_nodes_are_kept(self):
        out = masked()
        self.assertEqual([o["id"] for o in out["dump"]], [134, 126, 144])
        self.assertIn("PipeWire 1.6.2", out["provenance"])

    def test_addresses_become_one_placeholder_and_names_keep_their_prefix(self):
        out = masked()
        device, sink, internal = out["dump"]
        self.assertEqual(device["info"]["props"]["api.bluez5.address"], "02:00:00:00:00:01")
        self.assertEqual(device["info"]["props"]["device.name"], "bluez_card.02_00_00_00_00_01")
        self.assertEqual(sink["info"]["props"]["node.name"], "bluez_output.02:00:00:00:00:01")
        self.assertEqual(internal["info"]["props"]["node.name"], "bluez_output.02_00_00_00_00_01.1")

    def test_what_the_codec_reader_needs_is_kept(self):
        device, sink, _ = masked()["dump"]
        self.assertEqual(sink["info"]["props"]["api.bluez5.codec"], "ldac")
        self.assertEqual(sink["info"]["props"]["api.bluez5.profile"], "a2dp-sink")
        self.assertEqual(sink["info"]["props"]["device.id"], 134)
        self.assertEqual([p["name"] for p in device["info"]["params"]["EnumProfile"]],
                         ["off", "a2dp-sink-aac", "a2dp-sink"])
        self.assertEqual(device["info"]["params"]["Profile"][0]["index"], 131076)
        self.assertEqual(device["info"]["params"]["Props"][0]["bluetoothAudioCodec"], 7)

    def test_nothing_personal_is_printed(self):
        text = mp.mask(copy.deepcopy(RAW), "made up")
        for secret in (ADDR, UNDER, ADDR.lower(), NAME, "SN123456789", "quill", "hci0", "Route"):
            self.assertNotIn(secret, text)

    def test_a_name_that_reaches_a_kept_field_stops_the_output(self):
        raw = copy.deepcopy(RAW)
        raw[3]["info"]["params"]["EnumProfile"][1]["description"] = f"{NAME} music"
        with self.assertRaises(mp.Leak):
            mp.mask(raw, "made up")

    def test_an_address_that_reaches_a_kept_field_stops_the_output(self):
        for form in (ADDR, UNDER, ADDR.replace(":", "-"), ADDR.lower()):
            with self.subTest(form=form):
                raw = copy.deepcopy(RAW)
                raw[3]["info"]["params"]["Props"][0]["params"] = ["bluez5.peer", form]
                with self.assertRaises(mp.Leak):
                    mp.mask(raw, "made up")

    def test_an_address_in_the_note_stops_the_output(self):
        with self.assertRaises(mp.Leak):
            mp.mask(copy.deepcopy(RAW), f"headset {ADDR}")

    def test_the_model_may_be_named_in_the_note(self):
        raw = copy.deepcopy(RAW)
        raw[3]["info"]["props"]["device.alias"] = "WH-1000XM4"
        self.assertIn("WH-1000XM4", mp.mask(raw, "WH-1000XM4, Ubuntu"))

    def test_an_unreadable_name_loses_everything_but_its_prefix(self):
        raw = copy.deepcopy(RAW)
        raw[4]["info"]["props"]["node.name"] = "bluez_output.Quill"
        self.assertEqual(masked(raw)["dump"][1]["info"]["props"]["node.name"], "bluez_output.masked")

    def test_an_app_stream_name_that_is_a_generic_word_does_not_stop_the_output(self):
        # observed (owner's capture, 2026-12-06): a player's stream node named "Playback", a
        # word of the kept profile descriptions ("High Fidelity Playback (A2DP Sink, ...)").
        raw = copy.deepcopy(RAW)
        raw[3]["info"]["params"]["EnumProfile"][1]["description"] = \
            "High Fidelity Playback (A2DP Sink, codec AAC)"
        raw.append({"id": 90, "type": "PipeWire:Interface:Node",
                    "info": {"props": {"media.class": "Stream/Output/Audio", "media.name": "Playback",
                                       "node.name": "some-player"}}})
        out = masked(raw)
        self.assertEqual([o["id"] for o in out["dump"]], [134, 126, 144])

    def test_a_file_that_is_not_a_capture_is_refused(self):
        with self.assertRaises(ValueError):
            mp.mask({"dump": []}, "made up")


if __name__ == "__main__":
    unittest.main()
