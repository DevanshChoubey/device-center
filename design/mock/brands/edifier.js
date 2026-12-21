/* Edifier: demo device and scenes of the settings page (gap G138). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. The app's side is crates/dc-app/src/view/brands/edifier.rs; the reasons are dc-api's,
   as sentences. "kit.model": "none" is a device with nothing to show, which the app titles "Settings", with no footnote. */
KIT.brand({
  group: "Edifier settings",
  devices: [{
    id: "edifier", name: "Shelf Buds", model: "Edifier headphones or earbuds", brand: "Edifier", cls: "earbuds", tone: "#4fb0e8",
    parts: [{ key: "l", label: "Left", pct: 82 }, { key: "r", label: "Right", pct: 79 }, { key: "c", label: "Case", pct: 55 }],
    about: { firmware: "1.0.1" },
    page: d => {
      const none = fv("kit.model", "") === "none", quiet = fv("edifier.noise.read", "") === "noanswer";
      if (none && fv("edifier.noise.read", "").includes("channel")) Object.assign(d, { parts: d.parts.map(p => ({ ...p, pct: null })), about: {} }); // nothing is read
      return { groups: [{ title: none || quiet ? "Settings" : "Noise control", rows: [
        { type: "modes", key: "noise", title: "Noise control", value: "nc",
          options: [["nc", "nc", "Noise Cancelling"], ["ambient", "transparency", "Ambient"], ["off", "off", "Off"]],
          words: v => ({ nc: "Noise cancelling", ambient: "Ambient sound", off: "Off" })[v] },
        !quiet && { type: "reason", text: "Device Center does not know which Edifier model this is." }] }],
        note: none || quiet ? " " : "" };
    }
  }],
  scenes: {
    "edifier": ["Noise cancelling, model not known", { dev: "edifier" }],
    "edifier-wait": ["Mode waiting", { dev: "edifier", f: { noise: "nc>ambient" } }],
    "edifier-failed": ["Mode not confirmed", { dev: "edifier", f: { noise: "nc!ambient" } }],
    "edifier-nochannel": ["No control channel", { dev: "edifier", f: { "kit.model": "none", "noise.read": "none:No Edifier control channel found; reconnect the device to try again." } }],
    "edifier-othermodes": ["Modes this app does not know", { dev: "edifier", f: { "kit.model": "none", "noise.read": "none:These earbuds use noise control modes Device Center does not know." } }],
    "edifier-unrec": ["Unrecognised mode", { dev: "edifier", f: { "noise.unrec": "0x09 locked" } }],
    "edifier-reading": ["First read", { dev: "edifier", f: { "kit.state": "reading" } }],
    "edifier-noanswer": ["No answer", { dev: "edifier", f: { "noise.read": "noanswer" } }],
    "edifier-busy": ["Another app has the channel", { dev: "edifier", f: { "kit.state": "busy" } }],
    "edifier-earlier": ["Values from earlier", { dev: "edifier", f: { "kit.state": "earlier" } }],
    "edifier-stale": ["Connection lost", { dev: "edifier", f: { "kit.link": "stale" } }]
  }
});
