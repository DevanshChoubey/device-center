/* Bose: demo devices and scenes of the settings page (G132). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. Each model's rows are what dc-api offers for it (crates/dc-api/src/bose_offer.rs).
   An EQ preset is three band gains, not a value of its own: a write of one is told on the preset row, any other on its band.
   "Announce battery level" is drawn only once the device has reported that it has it. */
(() => {
  const signed = v => Number(v) > 0 ? `+${v}` : `${v}`, inEar = v => v === "in" ? "In ear" : "Not in ear";
  const PRESET = { flat: [0, 0, 0], bass: [8, 0, 0], "bass-less": [-8, -2, 0], treble: [0, 0, 6], "treble-less": [0, -2, -6] };
  const LEVELS = [["off", "Off"], ["low", "Low"], ["medium", "Medium"], ["high", "High"]];
  const LANG = ["English (UK)", "English (US)", "French", "Italian", "German", "Spanish (Spain)", "Spanish (Mexico)"].map(l => [l]);
  const band = (key, title, value) => ({ type: "slider", key, title, value, min: -8, max: 8, words: signed });
  const sidetone = value => ({ type: "choice", key: "side", title: "Sidetone", sub: "Hear yourself on calls", value, options: LEVELS });
  const prompts = (languages, announce) => ({ title: "Voice prompts", rows: [
    { type: "switch", key: "prompts", title: "Voice prompts", value: "on" },
    { type: "choice", key: "lang", title: "Prompt language", value: "English (US)", options: languages },
    announce && !["reading", "noanswer", "busy", "bad"].includes(fv("kit.state", "")) && { type: "switch", key: "battery", title: "Announce battery level", value: "off" }] });
  const worn = [{ type: "value", key: "left", title: "Left earbud", value: "in", words: inEar }, { type: "value", key: "right", title: "Right earbud", value: "out", words: inEar }];
  const ultra = (d, f) => { const g = PRESET[f("eq")] || PRESET.flat; return { groups: [
    { title: "Noise control", rows: [
      { type: "choice", key: "mode", title: "Mode", value: "Quiet", options: [["Quiet"], ["Aware"], ["Immersion"]] },
      { type: "value", key: "nc", title: "Noise cancelling level", value: "10", sub: "The mode sets the noise cancelling level on this model; choose a mode instead." }] },
    { title: "Sound", rows: [
      { type: "choice", key: "eq", title: "EQ preset", value: "flat", options: [["flat", "Flat"], ["bass", "Bass boost"], ["bass-less", "Bass reducer"], ["treble", "Treble boost"], ["treble-less", "Treble reducer"]],
        words: v => ({ flat: "Flat", bass: "Bass boost", "bass-less": "Bass reducer", treble: "Treble boost", "treble-less": "Treble reducer" })[v] || "Custom" },
      band("low", "Bass", g[0]), band("mid", "Mid", g[1]), band("high", "Treble", g[2]),
      { type: "choice", key: "spatial", title: "Spatial audio", value: "Off", options: [["Off"], ["Still"], ["Motion"]] }] },
    { title: "On calls", rows: [sidetone("medium"), { type: "switch", key: "answer", title: "Auto answer", sub: "Answers calls while you wear the earbuds", value: "off" }] },
    { title: "Wearing", rows: [...worn,
      { type: "switch", key: "pause", title: "Auto pause", sub: "The earbuds pause music when one comes out", value: "on" },
      { type: "switch", key: "transp", title: "Auto transparency", sub: "The earbuds switch to transparency when one comes out", value: "on" }] },
    prompts(LANG, true),
    { title: "Connected devices", rows: [{ type: "switch", key: "two", title: "Connect to two devices", value: "on",
      sub: f("two") === "off" ? "The earbuds keep one connection at a time." : "Turning it off disconnects the other device." }] }] }; };
  const qc35 = hasSidetone => () => ({ groups: [
    { title: "Noise control", rows: [{ type: "choice", key: "anr", title: "Noise cancelling", value: "high", options: [["off", "Off"], ["low", "Low"], ["high", "High"]] }] },
    ...(hasSidetone ? [{ title: "On calls", rows: [sidetone("low")] }] : []),
    prompts(LANG, false),
    { title: "Power", rows: [{ type: "choice", key: "sleep", title: "Auto power off", value: "20", options: [["0", "Never"], ["5", "5 min"], ["20", "20 min"], ["40", "40 min"], ["60", "1 hour"], ["180", "3 hours"]] }] }] });
  const reads = rows => d => ({ readOnly: "Settings for this model aren't supported yet; what it reports is shown.",
    groups: [{ title: "Readings", rows: [...rows, { type: "value", key: "fw", title: "Firmware", value: d.about.firmware }] }] });
  const buds = [{ key: "l", label: "Left", pct: 70 }, { key: "r", label: "Right", pct: 65 }, { key: "c", label: "Case", pct: 50 }], one = [{ key: "h", label: "Battery", pct: 80 }];
  const B = { brand: "Bose", tone: "#4fb0e8" };
  KIT.brand({
    group: "Bose settings",
    devices: [
      { ...B, id: "bose", name: "Harbour Buds", model: "Bose QuietComfort Ultra Earbuds", cls: "earbuds", parts: buds, about: { firmware: "1.2.3" }, page: ultra },
      { ...B, id: "bose35", name: "Old Cans", model: "Bose QuietComfort 35 II", cls: "headphones", parts: one, about: { firmware: "4.8.1" }, page: qc35(true) },
      { ...B, id: "bose35a", name: "Older Cans", model: "Bose QuietComfort 35", cls: "headphones", parts: one, about: { firmware: "2.0.0" }, page: qc35(false) },
      { ...B, id: "bosebuds", name: "Pier Buds", model: "Bose QuietComfort Earbuds II", cls: "earbuds", parts: buds, about: { firmware: "2.0.0" }, page: reads(worn) },
      { ...B, id: "bosehead", name: "Harbour Cans", model: "Bose QuietComfort Ultra Headphones", cls: "headphones", parts: one, about: { firmware: "1.2.3" }, page: reads([]) }],
    scenes: {
      "bose": ["QuietComfort Ultra Earbuds", { dev: "bose" }],
      "bose-mode-wait": ["Mode waiting", { dev: "bose", f: { mode: "Quiet>Aware" } }],
      "bose-mode-failed": ["Mode not confirmed", { dev: "bose", f: { mode: "Quiet!Immersion" } }],
      "bose-mode-own": ["A mode of the user's own", { dev: "bose", f: { mode: "mode 4 (name not read)" } }],
      "bose-eq-wait": ["EQ preset waiting", { dev: "bose", f: { eq: "flat>bass" } }],
      "bose-eq-custom": ["A band set by hand", { dev: "bose", f: { eq: "custom", low: "3", high: "-2" } }],
      "bose-band-failed": ["A band not confirmed", { dev: "bose", f: { low: "0!4" } }],
      "bose-refused": ["Refused before it was sent", { dev: "bose", f: { "spatial.refused": "too many requests are waiting for the device; wait for them to finish" } }],
      "bose-unrec": ["Unrecognised sidetone", { dev: "bose", f: { "side.unrec": "0x05" } }],
      "bose-error": ["One setting not reported", { dev: "bose", f: { "two.read": "none:the device reported an error for this request" } }],
      "bose-reading": ["Reading", { dev: "bose", f: { "kit.state": "reading" } }],
      "bose-noanswer": ["No answer", { dev: "bose", f: { "kit.state": "noanswer" } }],
      "bose-busy": ["Another app holds the channel", { dev: "bose", f: { "kit.state": "busy" } }],
      "bose-earlier": ["Values from earlier", { dev: "bose", f: { "kit.state": "earlier" } }],
      "bose-lost": ["Connection lost", { dev: "bose", f: { "kit.link": "stale" } }],
      "bose-qc35ii": ["QuietComfort 35 II", { dev: "bose35" }],
      "bose-qc35": ["QuietComfort 35", { dev: "bose35a" }],
      "bose-reads": ["Read only: QuietComfort Earbuds II", { dev: "bosebuds" }],
      "bose-reads-headphones": ["Read only: QuietComfort Ultra Headphones", { dev: "bosehead" }]
    }
  });
})();
