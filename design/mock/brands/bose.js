/* Bose: demo devices and scenes of the settings page (G132). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. Each model's rows are what dc-api offers for it (crates/dc-api/src/bose_offer.rs).
   An EQ preset is three band gains, not a value of its own: a write of one is told on the preset row, any other on its band.
   "Announce battery level" is drawn only once the device has reported that it has it. A setting that is not changed on a model
   shows its value and dc-api's reason, said once per reading, or once in the footnote where most rows have it. */
(() => {
  const signed = v => Number(v) > 0 ? `+${v}` : `${v}`, inEar = v => v === "in" ? "In ear" : "Not in ear";
  const PRESET = { flat: [0, 0, 0], bass: [8, 0, 0], "bass-less": [-8, -2, 0], treble: [0, 0, 6], "treble-less": [0, -2, -6] };
  const LEVELS = [["off", "Off"], ["low", "Low"], ["medium", "Medium"], ["high", "High"]];
  const LANG = ["English (UK)", "English (US)", "French", "Italian", "German", "Spanish (Spain)", "Spanish (Mexico)"].map(l => [l]);
  const band = (key, title, value) => ({ type: "slider", key, title, value, min: -8, max: 8, words: signed });
  const sidetone = value => ({ type: "choice", key: "side", title: "Sidetone", sub: "Hear yourself on calls", value, options: LEVELS });
  /* Not known to be on the device before it answered. */
  const answered = () => !["reading", "noanswer", "busy", "bad"].includes(fv("kit.state", ""));
  const prompts = (languages, announce) => ({ title: "Voice prompts", rows: [
    { type: "switch", key: "prompts", title: "Voice prompts", value: "on" },
    { type: "choice", key: "lang", title: "Prompt language", value: "English (US)", options: languages },
    announce && answered() && { type: "switch", key: "battery", title: "Announce battery level", value: "off" }] });
  const worn = [{ type: "value", key: "left", title: "Left earbud", value: "in", words: inEar }, { type: "value", key: "right", title: "Right earbud", value: "out", words: inEar }];
  const SHOWN = "Not confirmed on this model yet, so Device Center only shows it.";
  const ONLY = "Device Center only shows the settings without a control on this model. Change them in the Bose app.";
  const MODE_SETS = "The mode sets the noise cancelling level on this model; choose a mode instead.";
  const only = (key, title, value, sub, words) => ({ type: "value", key, title, value, sub, words });
  const EQS = [["flat", "Flat"], ["bass", "Bass boost"], ["bass-less", "Bass reducer"], ["treble", "Treble boost"], ["treble-less", "Treble reducer"]];
  const eq = (f, max) => { const g = PRESET[f("eq")] || PRESET.flat, b = (k, t, v) => ({ ...band(k, t, v), min: -max, max }); return [
    { type: "choice", key: "eq", title: "EQ preset", value: "flat", options: EQS, words: v => (EQS.find(o => o[0] === v) || [0, "Custom"])[1] }, b("low", "Bass", g[0]), b("mid", "Mid", g[1]), b("high", "Treble", g[2])]; };
  /* Spatial audio and all times of the QuietComfort Ultra Headphones, the times of the 700 and the mode of the QuietComfort Headphones (2nd Gen):
     approved 2026-12-26 by the coordinator, under the owner's delegation. */
  const SLEEP = [["0", "Never"], ["5", "5 min"], ["20", "20 min"], ["40", "40 min"], ["60", "1 hour"], ["180", "3 hours"]];
  const cans = (d, f) => ({ groups: [
    { title: "Noise control", rows: [
      { type: "choice", key: "mode", title: "Mode", value: "Quiet", options: [["Quiet"], ["Aware"], ["Immersion"]] }, only("nc", "Noise cancelling level", "10", MODE_SETS)] },
    { title: "Sound", rows: [...eq(f, 10), { type: "choice", key: "spatial", title: "Spatial audio", value: "Off", options: [["Off"], ["Still"], ["Motion"]] }] },
    { title: "On calls", rows: [sidetone("medium"), { type: "switch", key: "answer", title: "Auto answer", sub: "Answers calls while you wear the headphones", value: "off" }] },
    { title: "Wearing", rows: [{ type: "switch", key: "pause", title: "Auto pause", sub: "The headphones pause music when you take them off", value: "on" }] },
    prompts(LANG, true),
    { title: "Connected devices", rows: [{ type: "switch", key: "two", title: "Connect to two devices", value: "on",
      sub: f("two") === "off" ? "The headphones keep one connection at a time." : "Turning it off disconnects the other device." }] },
    { title: "Power", rows: [{ type: "choice", key: "sleep", title: "Auto power off", value: "60", options: SLEEP }] }] });
  /* The Noise Cancelling Headphones 700 has no modes: its level is a setting, and changes only while noise cancelling is on. */
  /* What the device answers for (2026-12-28): small switches, and what its shortcut does. Only what it lists itself can be chosen. */
  const press = "Press and hold";
  const sw = (key, title, value, sub) => ({ type: "switch", key, title, value, sub });
  const nc700 = (d, f) => ({ groups: [
    { title: "Noise control", rows: [{ type: "switch", key: "anc", title: "Noise cancelling", value: "on" },
      { type: "slider", key: "level", title: "Noise cancelling level", value: "6", min: 0, max: 10, words: v => `${v}`, locked: f("anc") === "off" && "The level changes only while noise cancelling is on." },
      sw("keep", "Remember the noise cancelling level", "on")] },
    { title: "Sound", rows: eq(f, 10) },
    { title: "On calls", rows: [sidetone("medium")] },
    { title: "Controls", rows: [{ type: "choice", key: "short", title: "Shortcut", sub: press, value: "Battery level", options: [["Battery level"], ["Wind block"], ["Spotify"]] }] },
    { title: "Connected devices", rows: [only("two", "Connect to two devices", "On", "This model does not let multipoint be switched.")] },
    { title: "Power", rows: [{ type: "choice", key: "sleep", title: "Auto power off", value: "180", options: SLEEP }] }] });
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
    { title: "Connected devices", rows: [only("two", "Connect to two devices", "On", SHOWN)] }] }; };
  const qc35 = hasSidetone => () => ({ groups: [
    { title: "Noise control", rows: [{ type: "choice", key: "anr", title: "Noise cancelling", value: "high", options: [["off", "Off"], ["low", "Low"], ["high", "High"]] }] },
    ...(hasSidetone ? [{ title: "On calls", rows: [sidetone("low")] }] : []),
    prompts(LANG, false),
    { title: "Power", rows: [{ type: "choice", key: "sleep", title: "Auto power off", value: "20", options: [["0", "Never"], ["5", "5 min"], ["20", "20 min"], ["40", "40 min"], ["60", "1 hour"], ["180", "3 hours"]] }] }] });
  const NOTHING = "Settings for this model aren't supported yet; what it reports is shown.";
  const reads = d => ({ readOnly: NOTHING, groups: [{ title: "Readings", rows: [{ type: "value", key: "fw", title: "Firmware", value: d.about.firmware }] }] });
  /* Most rows are only shown for the same reason, so the footnote says it and the rows are bare values. */
  const most = (d, f) => ({ groups: [
    { title: "Noise control", rows: [only("mode", "Mode", "Quiet", SHOWN), only("nc", "Noise cancelling level", "10", "The mode sets the noise cancelling level on this model.")] },
    { title: "Sound", rows: [...eq(f, 10), sw("autovol", "Adaptive volume", "off", "The volume follows the noise around you, so it can get louder by itself.")] },
    { title: "On calls", rows: [sidetone("medium"), sw("answer", "Auto answer", "off", "Answers calls while you wear the earbuds")] },
    { title: "Wearing", rows: [sw("pause", "Auto pause", "on", "The earbuds pause music when one comes out"),
      sw("transp", "Auto transparency", "on", "The earbuds switch to transparency when one comes out"), sw("worn", "Notice when worn", "on", "The next settings need this.")] },
    { title: "Controls", rows: [sw("touch", "Touch controls", "on", "When this is off, touching does nothing."),
      { type: "choice", key: "sl", title: "Left shortcut", sub: press, value: "Next mode", options: [["Voice assistant"], ["Nothing"], ["Next mode"]] },
      { type: "choice", key: "sr", title: "Right shortcut", sub: press, value: "Voice assistant", options: [["Voice assistant"], ["Nothing"], ["Next mode"]] }] },
    prompts(LANG, true),
    { title: "Power", rows: [sw("flip", "Turn off when upside down", "off"), sw("still", "Turn off when lying still", "on")] }] });
  const shows = () => ({ readOnly: ONLY, groups: [
    { title: "Noise control", rows: [only("mode", "Mode", "Quiet"), only("nc", "Noise cancelling level", "10", "The mode sets the noise cancelling level on this model.")] },
    { title: "Sound", rows: [only("eq", "EQ preset", "Flat"), only("low", "Bass", "0"), only("mid", "Mid", "0"), only("high", "Treble", "0")] },
    { title: "On calls", rows: [only("side", "Sidetone", "Medium"), only("answer", "Auto answer", "Off")] },
    { title: "Wearing", rows: [only("pause", "Auto pause", "On"), only("transp", "Auto transparency", "On")] },
    { title: "Voice prompts", rows: [only("prompts", "Voice prompts", "On"), only("lang", "Prompt language", "English (US)")] }] });
  const buds = [{ key: "l", label: "Left", pct: 70 }, { key: "r", label: "Right", pct: 65 }, { key: "c", label: "Case", pct: 50 }], one = [{ key: "h", label: "Battery", pct: 80 }];
  const B = { brand: "Bose", tone: "#4fb0e8" };
  KIT.brand({
    group: "Bose settings",
    devices: [
      { ...B, id: "bose", name: "Harbour Buds", model: "Bose QuietComfort Ultra Earbuds", cls: "earbuds", parts: buds, about: { firmware: "1.2.3" }, page: ultra },
      { ...B, id: "bose35", name: "Old Cans", model: "Bose QuietComfort 35 II", cls: "headphones", parts: one, about: { firmware: "4.8.1" }, page: qc35(true) },
      { ...B, id: "bose35a", name: "Older Cans", model: "Bose QuietComfort 35", cls: "headphones", parts: one, about: { firmware: "2.0.0" }, page: qc35(false) },
      { ...B, id: "bosebuds", name: "Pier Buds", model: "Bose QuietComfort Earbuds II", cls: "earbuds", parts: buds, about: { firmware: "2.0.0" }, page: (d, f) => fv("kit.model") === "shown" ? shows() : most(d, f) },
      { ...B, id: "bosehead", name: "Harbour Cans", model: "Bose QuietComfort Ultra Headphones", cls: "headphones", parts: one, about: { firmware: "1.2.3" }, page: cans },
      { ...B, id: "bose700", name: "Desk Cans", model: "Bose Noise Cancelling Headphones 700", cls: "headphones", parts: one, about: { firmware: "1.2.3" }, page: nc700 },
      { ...B, id: "boseqc2", name: "Pier Cans", model: "Bose QuietComfort Headphones (2nd Gen)", cls: "headphones", parts: one, about: { firmware: "7.8.9" },
        page: (d, f) => ({ groups: [{ title: "Noise control", rows: [{ type: "choice", key: "mode", title: "Mode", value: "Quiet", options: [["Quiet"], ["Aware"], ["Immersion"]] }] },
          { title: "Sound", rows: eq(f, 10) }, { title: "On calls", rows: [sidetone("medium")] }] }) },
      { ...B, id: "bosesport", name: "Track Buds", model: "Bose Sport Open Earbuds", cls: "earbuds", parts: buds, about: { firmware: "7.8.9" }, page: reads }],
    scenes: {
      "bose": ["QuietComfort Ultra Earbuds", { dev: "bose" }],
      "bose-mode-wait": ["Mode waiting", { dev: "bose", f: { mode: "Quiet>Aware" } }],
      "bose-mode-failed": ["Mode not confirmed", { dev: "bose", f: { mode: "Quiet!Immersion" } }],
      "bose-mode-own": ["A mode of the user's own", { dev: "bose", f: { mode: "mode 4 (name not read)" } }],
      "bose-eq-wait": ["EQ preset waiting", { dev: "bose", f: { eq: "flat>bass" } }],
      "bose-eq-custom": ["A band set by hand", { dev: "bose", f: { eq: "custom", low: "3", high: "-2" } }],
      "bose-band-failed": ["A band not confirmed", { dev: "bose", f: { low: "0!4" } }],
      "bose-refused": ["Refused before it was sent", { dev: "bose", f: { "spatial.refused": "too many requests are waiting for the device; wait for them to finish" } }],
      "bose-unrec": ["Unrecognised sidetone", { dev: "bosehead", f: { "side.unrec": "0x05" } }],
      "bose-error": ["One setting not reported", { dev: "bose", f: { "two.read": "none:the device reported an error for this request" } }],
      "bose-reading": ["Reading", { dev: "bose", f: { "kit.state": "reading" } }],
      "bose-noanswer": ["No answer", { dev: "bose", f: { "kit.state": "noanswer" } }],
      "bose-busy": ["Another app holds the channel", { dev: "bose", f: { "kit.state": "busy" } }],
      "bose-earlier": ["Values from earlier", { dev: "bose", f: { "kit.state": "earlier" } }],
      "bose-lost": ["Connection lost", { dev: "bose", f: { "kit.link": "stale" } }],
      "bose-qc35ii": ["QuietComfort 35 II", { dev: "bose35" }],
      "bose-qc35": ["QuietComfort 35", { dev: "bose35a" }],
      "bose-reads": ["Read only (no model is left)", { dev: "bosebuds", f: { "kit.model": "shown" } }],
      "bose-own": ["What the device answers for: QuietComfort Earbuds II", { dev: "bosebuds" }],
      "bose-own-wait": ["A shortcut waiting", { dev: "bosebuds", f: { sl: "Next mode>Nothing" } }],
      "bose-reads-headphones": ["Read only: Sport Open Earbuds", { dev: "bosesport" }],
      "bose-qc2": ["QuietComfort Headphones (2nd Gen)", { dev: "boseqc2" }],
      "bose-left-out": ["Left earbud not reported", { dev: "bose", f: { "left.read": "none:The earbuds do not reliably report when this one is out." } }],
      "bose-ultra-headphones": ["QuietComfort Ultra Headphones", { dev: "bosehead" }],
      "bose-nc700": ["Noise Cancelling Headphones 700", { dev: "bose700" }],
      "bose-nc700-off": ["Noise cancelling off: the level is locked", { dev: "bose700", f: { anc: "off" } }]
    }
  });
})();
