/* Huawei and Honor: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional; the modes, levels and presets of a model are dc-protocol's (huawei/models.rs). */
(() => {
  const MODE = { nc: "Noise cancelling", off: "Off", aware: "Awareness" };
  const LEVEL = { dynamic: "Dynamic", cozy: "Cozy", general: "General", ultra: "Ultra" };
  const modes = (...m) => ({ type: "modes", key: "nc", title: "Noise control", value: "nc", words: v => MODE[v],
    options: m.map(v => [v, { nc: "nc", off: "off", aware: "transparency" }[v], v === "nc" ? "Noise Cancelling" : MODE[v]]) });
  const wear = { type: "switch", key: "wear", title: "Wearing detection", sub: "The earbuds pause the music when you take one out", value: "on" };
  const parts = [{ key: "l", label: "Left", pct: 80 }, { key: "r", label: "Right", pct: 85 }, { key: "c", label: "Case", pct: 60 }];
  KIT.brand({
    group: "Huawei and Honor settings",
    devices: [
      { id: "hw", name: "Demo FreeBuds", model: "HUAWEI FreeBuds 6i", brand: "Huawei", cls: "earbuds", parts, about: { firmware: "1.0.0.100" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [
            modes("nc", "off", "aware"),
            // The app reads the level only while noise cancelling is on.
            f("nc") === "" || f("nc") === "nc"
              ? { type: "choice", key: "level", title: "Noise cancelling level", value: "dynamic", options: Object.entries(LEVEL) }
              : { type: "value", title: "Noise cancelling level", value: null, sub: "Available while noise cancelling is on." } ] },
          { title: "Sound", rows: [
            { type: "choice", key: "eq", title: "Equalizer", value: "default", options: [["default", "Default"], ["bass", "Bass"], ["treble", "Treble"], ["voice", "Voice"]] },
            { type: "switch", key: "latency", title: "Low latency", value: "off" } ] },
          { title: "Wearing", rows: [
            wear,
            { type: "value", title: "Left earbud in your ear", value: "Yes" },
            { type: "value", title: "Right earbud in your ear", value: "No" } ] } ] }) },
      // Its equalizer is in one source only: tried in try-it.js.
      { id: "hwse", name: "Demo SE 2", model: "HUAWEI FreeBuds SE 2", brand: "Huawei", cls: "earbuds", parts, about: { firmware: "5.0.0.110" },
        page: () => ({ groups: [
          { title: "Sound", rows: [{ type: "switch", key: "latency", title: "Low latency", value: "off" }] },
          { title: "Wearing", rows: [wear] } ] }) },
      { id: "honor", name: "Demo X5s", model: "HONOR CHOICE Earbuds X5s Pro", brand: "Honor", cls: "earbuds", parts, about: { firmware: "1.0.0.1" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [modes("nc", "off", "aware")] },
          { title: "Wearing", rows: [{ ...wear, readOnly: "The earbuds answer this change and do not make it." }] } ] }) } ],
    scenes: {
      "huawei": ["Huawei", { dev: "hw" }],
      "huawei-off": ["Level while noise control is off", { dev: "hw", f: { nc: "off" } }],
      "huawei-wait": ["Mode waiting", { dev: "hw", f: { nc: "nc>aware" } }],
      "huawei-failed": ["Level not confirmed", { dev: "hw", f: { level: "dynamic!cozy" } }],
      "huawei-unrec": ["Preset not known", { dev: "hw", f: { "eq.unrec": "0x64" } }],
      "huawei-reading": ["Reading", { dev: "hw", f: { "kit.state": "reading" } }],
      "huawei-noanswer": ["No answer", { dev: "hw", f: { "kit.state": "noanswer" } }],
      "huawei-busy": ["Another app has the channel", { dev: "hw", f: { "kit.state": "busy" } }],
      "huawei-stale": ["Link lost", { dev: "hw", f: { "kit.link": "stale" } }],
      "huawei-honor": ["Honor", { dev: "honor" }]
    }
  });
})();
