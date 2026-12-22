/* Pixel Buds: demo devices and scenes of the settings page (G134). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. The app: crates/dc-app/src/view/brands/pixel.rs. */
(() => {
  const PRESETS = { "Default": [0, 0, 0, 0, 0], "Bass boost": [5, 3, 0, 0, 0], "Bass reducer": [-5, -1.5, 0, 0, 0],
    "Balanced": [-3.5, 0.5, 1, -1, 2.5], "Vocal boost": [-1, 0, 4, 2, 0], "Clarity": [-2, 0, 2, 3, 5], "Last saved": [2, 1, 0, 1, 0.3] };
  const BANDS = ["Low bass", "Bass", "Mid", "Treble", "Upper treble"];
  const signed = v => `${+v > 0 ? "+" : ""}${+v}`, db = v => `${signed(v)} dB`;
  const NC = { off: "Off", transparency: "Transparency", nc: "Noise cancelling", adaptive: "Adaptive", none: "not available right now", x7: "unrecognised value (0x07)" };
  const LR = v => +v ? `${Math.abs(+v)} to the ${+v < 0 ? "left" : "right"}` : "Middle";
  const NOT_SHOWN = "Not confirmed on this model yet, so Device Center only shows it.";
  const ONLY_SHOWN = "Device Center only shows the settings without a control on this model. Change them in the Pixel Buds app.";
  const NOT_KNOWN = "This app could not tell which Pixel Buds model this is, and models differ here.";
  const page = (d, f) => {
    const m = fv("kit.model", ""), eq = f("eq") || "Bass boost", bands = PRESETS[eq] || [1, 2, 0, 0.3, -2];
    const options = [["off", "off", "Off"], ["transparency", "transparency", "Transparency"], ["nc", "nc", "Noise Cancelling"]];
    if (!["quiet", "nomodes"].includes(m) && fv("kit.state", "") !== "reading") options.push(["adaptive", "adaptive", "Adaptive"]);
    const why = { quiet: "These buds have not shown Adaptive, neither as their mode nor in their press-and-hold modes.",
      nomodes: "Adaptive is offered once the buds report their noise control modes." }[m];
    const refused = (key, title, what) => ({ type: "value", title, value: null, sub: `These earbuds do not report ${what}.` });
    /* One reading is behind the preset and the bands: without a value it is one row. */
    const unread = ["noanswer", "busy", "bad"].includes(fv("kit.state", "")) || d.unread;
    const eqRows = unread ? [{ type: "value", key: "eq", title: "Equalizer", value: null }] : m === "less" ? [refused("eq", "Equalizer", "the equalizer")] : [
      { type: "choice", key: "eq", title: "EQ preset", value: "Bass boost", options: Object.keys(PRESETS).map(x => [x, x]) },
      ...BANDS.map((title, i) => ({ type: "slider", key: `b${i}`, title, value: bands[i], min: -6, max: 6, step: 1, words: db }))];
    d.model = { quiet: "Google Pixel Buds Pro", shown: "Google Pixel Buds 2a", unknown: "Google Pixel Buds", less: "Google Pixel Buds" }[m] || "Google Pixel Buds Pro 2";
    /* What the models differ in. "quiet": the case sounds and head gestures are refused; "shown": nothing here is changed;
       "unknown" and "less": the model is not known, so none of it is read. */
    const rest = !["unknown", "less"].includes(m), shown = m === "shown";
    /* Where most settings are only shown, the footnote says why and the rows are bare values. */
    const bare = r => shown ? { type: "value", key: r.key, title: r.title, value: r.type === "switch" ? { on: "On", off: "Off" }[r.value] : r.words ? r.words(r.value) : r.value } : r;
    const sw = (key, title, sub, value = "on") => bare({ type: "switch", key, title, sub, value });
    const newer = (key, title, sub, what, value) => m === "quiet" ? { type: "value", title, value: null, sub: `These earbuds do not report ${what}.` } : sw(key, title, sub, value);
    const hold = side => bare({ type: "choice", key: `hold-${side}`, title: `Press and hold, ${side}`, value: side === "left" ? "Noise control" : "Voice assistant", options: [["Noise control"], ["Voice assistant"]] });
    const sound = rest ? [bare({ type: "slider", key: "balance", title: "Balance", value: 0, min: -100, max: 100, step: 5, words: LR }),
      sw("mono", "Mono audio", "The same sound in both earbuds", "off"), sw("talk", "Conversation detection", "Pauses and lets sound in when you speak"),
      newer("case", "Case alerts", undefined, "case alerts"), newer("return", "Case return sound", "When an earbud goes back in the case", "the case's return sound"),
      { type: "switch", key: "loud", title: "Volume notifications", value: "on", readOnly: "This notice protects your hearing, so Device Center only shows it." }] : [];
    const holdModes = m === "nomodes" ? { type: "value", title: "Press-and-hold modes", value: null, sub: `${d.name} did not answer.` } : m === "less" ? refused("modes", "Press-and-hold modes", "the noise control gesture loop") : { type: "value", key: "modes", title: "Press-and-hold modes",
      value: options.filter(o => o[0] !== "off").map(o => NC[o[0]]).join(", "), sub: shown ? undefined : rest ? NOT_SHOWN : NOT_KNOWN };
    /* One switch per mode where the modes can be changed (a Pro 2) and were read. The buds need two, so the last two stay on. */
    const MODES = [["off", "Noise control off", "off"], ["tr", "Transparency", "on"], ["nc", "Noise cancelling", "on"], ["ad", "Adaptive", "on", "When this is off, Noise control offers Adaptive only while it is in use."]];
    const on = MODES.filter(([k, , v]) => (f(`hm-${k}`) || v) === "on").map(x => x[0]);
    const modeSwitches = MODES.map(([k, title, value, sub]) => ({ type: "switch", key: `hm-${k}`, title, value, sub, locked: on.length <= 2 && on.includes(k) ? "At least two modes must stay on." : undefined }));
    const change = !m && !unread && fv("kit.state", "") !== "reading";
    const controls = rest ? [sw("ear", "In-ear detection", "The earbuds pause music when one comes out"), sw("touch", "Touch controls"), ...(unread ? [{ type: "value", key: "hold", title: "Press and hold", value: null }] : [hold("left"), hold("right")]),
      newer("head", "Head gestures", "Nod or shake your head to answer", "head gestures", "off")] : [];
    const multi = (f("multi") || "on") === "on" ? "Turning it off disconnects the other device." : "The earbuds keep one connection at a time.";
    return { note: shown ? ONLY_SHOWN : undefined, groups: [
      { title: "Noise control", note: why, rows: [m === "less" ? refused("nc", "Noise control", "noise control")
        : { type: "modes", key: "nc", title: "Noise control", value: "nc", options, words: x => NC[x] ?? x }] },
      { title: "Sound", rows: [{ type: "switch", key: "vol", title: "Volume EQ", value: "on" }, ...sound] },
      { title: "Equalizer", rows: [...eqRows, m === "less" ? refused("saved", "Last saved equalizer", "the last saved equalizer")
        : { type: "value", title: "Last saved equalizer", key: "saved", value: `${PRESETS["Last saved"].map(signed).join(" ")} dB` }] },
      { title: "Controls", rows: change ? controls : [...controls, holdModes] },
      ...(change ? [{ title: "Press-and-hold modes", note: "Press and hold, when set to Noise control, steps through the modes that are on.", rows: modeSwitches }] : []),
      ...(rest ? [{ title: "Connection", rows: [sw("multi", "Multipoint", multi)] }]
        : [{ title: "Other settings", rows: [{ type: "reason", text: "Not read: this app could not tell which Pixel Buds model this is, and models differ here." }] }])
    ] };
  };
  const at = f => ({ dev: "pixel", f });
  KIT.brand({
    group: "Pixel Buds settings",
    devices: [{ id: "pixel", name: "Pocket Buds", model: "Google Pixel Buds Pro 2", brand: "Google", cls: "earbuds", tone: "#4fb0e8",
      parts: [{ key: "l", label: "Left", pct: 72 }, { key: "r", label: "Right", pct: 65 }, { key: "c", label: "Case", pct: 40 }],
      about: { firmware: "1.2.300" }, page }],
    scenes: {
      "pixel": ["Pixel Buds, with Adaptive", at({})],
      "pixel-nc-wait": ["Adaptive waiting", at({ "nc": "nc>adaptive" })],
      "pixel-nc-failed": ["Adaptive not confirmed", at({ "nc": "nc!adaptive" })],
      "pixel-quiet": ["Buds that have not shown Adaptive", at({ "kit.model": "quiet" })],
      "pixel-shown": ["A model whose newer settings are only shown", at({ "kit.model": "shown" })],
      "pixel-unknown": ["A model this app cannot tell", at({ "kit.model": "unknown" })],
      "pixel-multi-off": ["Multipoint off", at({ "multi": "off" })],
      "pixel-multi-failed": ["Multipoint not confirmed", at({ "multi": "on!off" })],
      "pixel-hold-wait": ["Press and hold waiting", at({ "hold-left": "Noise control>Voice assistant" })],
      "pixel-modes-two": ["Press and hold: two modes left", at({ "hm-ad": "off" })],
      "pixel-modes-wait": ["Press-and-hold mode waiting", at({ "hm-off": "off>on" })],
      "pixel-modes-failed": ["Press-and-hold mode not confirmed", at({ "hm-off": "off!on" })],
      "pixel-balance-wait": ["Balance waiting", at({ "balance": "0>-30" })],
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
