/* JBL: demo devices and scenes of the settings page (gap G143). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. The app's side is crates/dc-app/src/view/brands/jbl.rs; what a model takes and every
   reason are dc-api's (crates/dc-api/src/jbl.rs), as sentences. "kit.model": "fastpair" is a device read over Google Fast Pair, because its own
   control link is not used; "nolink" is one without Fast Pair as well. */
(() => {
  const WORDS = { nc: "Noise cancelling", ambient: "Ambient Aware", talk: "TalkThru", off: "Off" };
  const MODES = [["nc", "nc", "Noise Cancelling"], ["ambient", "transparency", "Ambient Aware", "Ambient"], ["talk", "transparency", "TalkThru"], ["off", "off", "Off"]];
  const PRESETS = ["Jazz", "Vocal", "Bass", "Club", "Studio", "Extreme bass"].map(p => [p, p]);
  const SPATIAL = ["Off", "Music", "Movie", "Game"].map(p => [p, p]);
  const NO_LINK = "No JBL control link was found; close the JBL app on your phone, then reconnect the device to try again.";
  const noise = (modes, more = []) => ({ title: "Noise control", rows: [
    { type: "modes", key: "noise", title: "Noise control", value: "nc", options: modes, words: v => WORDS[v] || v }, ...more] });
  const sound = more => ({ title: "Sound", rows: [{ type: "choice", key: "eq", title: "Equalizer", value: "Bass", options: PRESETS }, ...more] });
  const level = { type: "slider", key: "level", title: "Noise cancelling level", value: 6, min: 1, max: 7, words: v => `${v} of 7` };
  const balance = v => v == 0 ? "Middle" : v < 0 ? `${-v} to the left` : `${v} to the right`;
  const bal = { type: "slider", key: "balance", title: "Balance", value: 0, min: -15, max: 15, words: balance };
  const prompts = { type: "switch", key: "prompts", title: "Voice prompts", sub: "Off leaves tones", value: "on" };
  const spatial = value => ({ type: "choice", key: "spatial", title: "Spatial sound", value, options: SPATIAL });
  const adaptive = { type: "switch", key: "adaptive", title: "Adaptive noise cancelling", value: "on" };
  const compensation = { type: "switch", key: "comp", title: "Automatic compensation", sub: "Makes up for how they sit", value: "on" };
  const worn = { type: "switch", key: "worn", title: "Pause when taken off", sub: "Playback goes on when you put them on again", value: "on" };
  const voice = { type: "choice", key: "voice", title: "VoiceAware", sub: "How much of your own voice you hear in a call", value: "Off", options: ["Off", "Low", "Medium", "High"].map(p => [p, p]) };
  const poweroff = { type: "choice", key: "poweroff", title: "Automatic power off", value: "Never", options: ["Never", "30 minutes", "1 hour", "2 hours"].map(p => [p, p]) };
  /* What the touch controls of an earbud are for; under it what each gesture does then. */
  const TOUCH = { "Playback": "One tap plays or pauses, two go to the next track, three to the previous one. Hold for the voice assistant",
    "Noise control": "One tap goes to the next noise control mode, two turn TalkThru on or off", "Volume": "One tap is louder, two are quieter" };
  const KEPT = "The earbud does something device-center could not set again, so it does not replace it.";
  const ear = (key, title, value) => ({ type: "choice", key, title, value, options: ["Playback", "Noise control", "Volume", "Nothing"].map(p => [p, p]), ...(TOUCH[value] ? { sub: TOUCH[value] } : {}) });
  const touch = (right = "Playback") => ({ title: "Touch controls", rows: [ear("left", "Left earbud", "Noise control"),
    right === "other" ? { ...ear("right", "Right earbud", "Something else"), locked: KEPT } : ear("right", "Right earbud", right)] });
  const untried = what => `Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried ${what} on this model yet. A change counts only when the earbuds confirm it.`;
  /* The Fast Pair page (fastpair.js) with one more group. */
  const fastPair = d => ({ groups: [
    { title: "Noise control", rows: [{ type: "value", title: "Noise control", value: null, sub: `${d.name} did not answer.` }] },
    { title: "Google Fast Pair", rows: [{ type: "value", title: "Model ID", value: "0xAABBCC" }],
      note: "Device Center reads only what the device shares through Google Fast Pair. The maker's app may have more settings." },
    { title: "JBL controls", rows: [{ type: "reason", text: NO_LINK }] }],
    readOnly: "Device Center found no setting it can change on this device." });
  const page = own => (d, f) => {
    const m = fv("kit.model", "");
    if (m === "fastpair") return fastPair(d);
    if (m === "nolink") {
      Object.assign(d, { parts: d.parts.map(p => ({ ...p, pct: null })), about: {} }); // nothing is read
      return { groups: [{ title: "Settings", rows: [{ type: "value", title: "Noise control", value: null, sub: NO_LINK }] }], note: " " };
    }
    return own(d, f);
  };
  const buds = (l, r, c) => [{ key: "l", label: "Left", pct: l }, { key: "r", label: "Right", pct: r }, { key: "c", label: "Case", pct: c }];
  KIT.brand({
    group: "JBL settings",
    devices: [
      { id: "jlive", name: "Train Cans", model: "JBL Live 770NC", brand: "JBL", cls: "headphones", tone: "#4fb0e8", about: { firmware: "4.9.0" },
        parts: [{ key: "main", label: "Headphones", pct: 90 }],
        page: page(() => ({ groups: [noise(MODES), sound([
          { type: "choice", key: "spatial", title: "Spatial sound", value: "Music", options: SPATIAL },
          { type: "switch", key: "low", title: "Low-volume equalizer", sub: "Changes the sound at low volume", value: "off" },
          { type: "slider", key: "balance", title: "Balance", value: 0, min: -15, max: 15, words: balance }]), { title: "More settings", rows: [
          { type: "choice", key: "voice", title: "VoiceAware", sub: "How much of your own voice you hear in a call", value: "Off", options: ["Off", "Low", "Medium", "High"].map(p => [p, p]) }, worn,
          { type: "switch", key: "prompts", title: "Voice prompts", sub: "Off leaves tones", value: "on" },
          { type: "choice", key: "poweroff", title: "Automatic power off", value: "Never", options: ["Never", "30 minutes", "1 hour", "2 hours"].map(p => [p, p]) }] }], note: untried("to change the automatic play and pause").replaceAll("the earbuds", "the headphones") })) },
      { id: "jflex", name: "Park Buds", model: "JBL Tune Flex 2", brand: "JBL", cls: "earbuds", tone: "#7aa56b", about: { firmware: "3.5.0" }, parts: buds(100, 100, 40),
        page: page(() => ({ groups: [noise(MODES, [level, adaptive, compensation]), sound([spatial("Off"), bal]), touch(fv("kit.touch", "Playback")), { title: "More settings", rows: [prompts, poweroff] }], note: untried("to change the voice prompts, the balance, spatial sound, the automatic power off, the touch controls, adaptive noise cancelling and automatic compensation") })) },
      { id: "jwave", name: "Beach Buds", model: "JBL Wave Buds 2", brand: "JBL", cls: "earbuds", tone: "#b67cff", about: { firmware: "2.7.0" }, parts: buds(100, 98, 61),
        page: page(() => ({ groups: [noise(MODES), { title: "Sound", rows: [bal] }, touch(), { title: "More settings", rows: [prompts, poweroff] }], note: untried("to change the balance, the automatic power off and the touch controls") })) },
      { id: "jtune", name: "Spare Buds", model: "JBL TUNE BUDS", brand: "JBL", cls: "earbuds", tone: "#93a0b8", about: { firmware: "6.1.0" }, parts: buds(null, 80, 70),
        page: page(() => ({ groups: [noise(MODES), { title: "Sound", rows: [bal] }, touch(), { title: "More settings", rows: [prompts] }], note: untried("a change") })) },
      /* No noise cancelling: the strip has three modes. */
      { id: "jflat", name: "Gym Buds", model: "JBL WAVE FLEX", brand: "JBL", cls: "earbuds", tone: "#e88b4f", about: { firmware: "2.2.0" }, parts: buds(90, 80, 70),
        page: page(() => ({ groups: [noise(MODES.slice(1)), touch()], note: untried("a change") })) },
      /* The newest frames: the modes can only be read, the rest is changed. */
      { id: "jnew", name: "Office Cans", model: "JBL Live 780NC", brand: "JBL", cls: "headphones", tone: "#6c7bd9", about: { firmware: "1.4.0" },
        parts: [{ key: "main", label: "Headphones", pct: 70 }],
        page: page(() => ({ groups: [{ title: "Noise control", rows: [{ type: "value", title: "Noise control", value: "Ambient Aware" }, adaptive, compensation] },
          { title: "Sound", rows: [spatial("Movie")] }, { title: "More settings", rows: [voice, prompts, poweroff] }], note: untried("a change").replaceAll("the earbuds", "the headphones") })) },
      /* Headphones without noise control. */
      { id: "jplain", name: "Hall Cans", model: "JBL Tune 520BT", brand: "JBL", cls: "headphones", tone: "#93a0b8", about: { firmware: "1.2.0" },
        parts: [{ key: "main", label: "Headphones", pct: 55 }],
        page: page(() => ({ groups: [{ title: "Sound", rows: [bal] }, { title: "More settings", rows: [prompts, poweroff] }], note: untried("a change").replaceAll("the earbuds", "the headphones") })) }],
    scenes: {
      "jbl": ["Headphones, all read", { dev: "jlive" }],
      "jbl-wait": ["Mode waiting", { dev: "jlive", f: { noise: "nc>talk" } }],
      "jbl-failed": ["Mode not confirmed", { dev: "jlive", f: { noise: "nc!talk" } }],
      "jbl-refused": ["Preset refused", { dev: "jlive", f: { "eq.refused": "The device refused the change" } }],
      "jbl-eq-wait": ["Preset waiting", { dev: "jlive", f: { eq: "Bass>Club" } }],
      "jbl-eq-custom": ["A curve of the JBL app", { dev: "jlive", f: { eq: "Custom" } }],
      "jbl-spatial-failed": ["Spatial sound not confirmed", { dev: "jlive", f: { spatial: "Music!Game" } }],
      "jbl-balance-wait": ["Balance waiting", { dev: "jlive", f: { balance: "0>-5" } }],
      "jbl-poweroff-failed": ["Power off not confirmed", { dev: "jlive", f: { poweroff: "Never!1 hour" } }],
      "jbl-buds": ["Earbuds with a level", { dev: "jflex" }],
      "jbl-level-wait": ["Level waiting", { dev: "jflex", f: { level: "6>3" } }],
      "jbl-touch-wait": ["Touch controls waiting", { dev: "jflex", f: { left: "Noise control>Volume" } }],
      "jbl-touch-other": ["Touch controls that are left alone", { dev: "jflex", f: { "kit.touch": "other" } }],
      "jbl-modes": ["Only the modes", { dev: "jwave" }],
      "jbl-modes-off": ["Only the modes, and it is off", { dev: "jwave", f: { noise: "off" } }],
      "jbl-three": ["Three modes, no noise cancelling", { dev: "jflat" }],
      "jbl-new": ["Mode shown only, the rest changed", { dev: "jnew" }],
      "jbl-plain": ["No noise control", { dev: "jplain" }],
      "jbl-readonly": ["A change nobody has tried", { dev: "jtune" }],
      "jbl-fastpair": ["Read over Fast Pair", { dev: "jwave", f: { "kit.model": "fastpair" } }],
      "jbl-nolink": ["No control link, no Fast Pair", { dev: "jlive", f: { "kit.model": "nolink" } }],
      "jbl-reading": ["First read", { dev: "jlive", f: { "kit.state": "reading" } }],
      "jbl-noanswer": ["No answer about the preset", { dev: "jlive", f: { "eq.read": "noanswer" } }],
      "jbl-earlier": ["Values from earlier", { dev: "jlive", f: { "kit.state": "earlier" } }],
      "jbl-stale": ["Connection lost", { dev: "jlive", f: { "kit.link": "stale" } }]
    }
  });
})();
