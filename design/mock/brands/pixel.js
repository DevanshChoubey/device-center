/* Pixel Buds: demo devices and scenes of the settings page (G134). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. The app: crates/dc-app/src/view/brands/pixel.rs. */
(() => {
  const PRESETS = { "Default": [0, 0, 0, 0, 0], "Bass boost": [5, 3, 0, 0, 0], "Bass reducer": [-5, -1, 0, 0, 0],
    "Balanced": [-3, 1, 1, -1, 3], "Vocal boost": [-1, 0, 4, 2, 0], "Clarity": [-2, 0, 2, 3, 5], "Last saved": [2, 1, 0, 1, 0.3] };
  const BANDS = ["Low bass", "Bass", "Mid", "Treble", "Upper treble"];
  const signed = v => `${+v > 0 ? "+" : ""}${+v}`, db = v => `${signed(v)} dB`;
  const NC = { off: "Off", transparency: "Transparency", nc: "Noise cancelling", adaptive: "Adaptive", none: "not available right now", x7: "unrecognised value (0x07)" };
  const page = (d, f) => {
    const m = fv("kit.model", ""), eq = f("eq") || "Bass boost", bands = PRESETS[eq] || [1, 2, 0, 0.3, -2];
    const options = [["off", "off", "Off"], ["transparency", "transparency", "Transparency"], ["nc", "nc", "Noise Cancelling"]];
    if (!m) options.push(["adaptive", "adaptive", "Adaptive"]);
    const why = { quiet: "These buds have not shown Adaptive, neither as their mode nor in their press-and-hold modes.",
      nomodes: "Adaptive is offered once the buds report their noise control modes." }[m];
    const refused = (key, title, what) => ({ type: "value", title, value: null, sub: `These earbuds do not report ${what}.` });
    /* One reading is behind the preset and the bands: without a value it is one row. */
    const unread = ["noanswer", "busy", "bad"].includes(fv("kit.state", "")) || d.unread;
    const eqRows = unread ? [{ type: "value", key: "eq", title: "Equalizer", value: null }] : m === "less" ? [refused("eq", "Equalizer", "the equalizer")] : [
      { type: "choice", key: "eq", title: "EQ preset", value: "Bass boost", options: Object.keys(PRESETS).map(x => [x, x]) },
      ...BANDS.map((title, i) => ({ type: "slider", key: `b${i}`, title, value: bands[i], min: -6, max: 6, step: 1, words: db }))];
    return { groups: [
      { title: "Noise control", note: why, rows: [m === "less" ? refused("nc", "Noise control", "noise control")
        : { type: "modes", key: "nc", title: "Noise control", value: "nc", options, words: x => NC[x] ?? x }] },
      { title: "Sound", rows: [{ type: "switch", key: "vol", title: "Volume EQ", value: "on" }] },
      { title: "Equalizer", rows: [...eqRows, m === "less" ? refused("saved", "Last saved equalizer", "the last saved equalizer")
        : { type: "value", title: "Last saved equalizer", key: "saved", value: `${PRESETS["Last saved"].map(signed).join(" ")} dB` }] }
    ] };
  };
  const at = f => ({ dev: "pixel", f });
  KIT.brand({
    group: "Pixel Buds settings",
    devices: [{ id: "pixel", name: "Pocket Buds", model: "Google Pixel Buds", brand: "Google", cls: "earbuds", tone: "#4fb0e8",
      parts: [{ key: "l", label: "Left", pct: 72 }, { key: "r", label: "Right", pct: 65 }, { key: "c", label: "Case", pct: 40 }],
      about: { firmware: "1.2.300" }, page }],
    scenes: {
      "pixel": ["Pixel Buds, with Adaptive", at({})],
      "pixel-nc-wait": ["Adaptive waiting", at({ "nc": "nc>adaptive" })],
      "pixel-nc-failed": ["Adaptive not confirmed", at({ "nc": "nc!adaptive" })],
      "pixel-quiet": ["Buds that have not shown Adaptive", at({ "kit.model": "quiet" })],
      "pixel-nomodes": ["Modes not reported", at({ "kit.model": "nomodes" })],
      "pixel-unworn": ["Noise control not available (not worn)", at({ "nc": "none" })],
      "pixel-refused": ["Noise control change refused", at({ "nc": "none", "nc.refused": "noise control is not available right now; the buds may have to be worn" })],
      "pixel-unrec": ["A noise mode this app does not know", at({ "nc": "x7" })],
      "pixel-vol-wait": ["Volume EQ waiting", at({ "vol": "on>off" })],
      "pixel-eq-wait": ["EQ preset waiting", at({ "eq": "Bass boost>Clarity" })],
      "pixel-eq-failed": ["EQ preset not confirmed", at({ "eq": "Bass boost!Clarity" })],
      "pixel-band-wait": ["One band waiting", at({ "b3": "0>2" })],
      "pixel-custom": ["Bands of no preset, set by the phone", at({ "eq": "Custom" })],
      "pixel-less": ["Buds that report less", at({ "kit.model": "less" })],
      "pixel-reading": ["Reading", at({ "kit.state": "reading" })],
      "pixel-noanswer": ["No answer", at({ "kit.state": "noanswer" })],
      "pixel-busy": ["Busy", at({ "kit.state": "busy" })],
      "pixel-earlier": ["Values from earlier", at({ "kit.state": "earlier" })],
      "pixel-lost": ["Link lost", at({ "kit.link": "stale" })],
      "pixel-nc-off": ["Not connected", at({ "kit.link": "off" })]
    }
  });
})();
