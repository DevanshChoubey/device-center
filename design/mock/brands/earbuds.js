/* SOUNDPEATS, TRUEFREE and EarFun: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. What each model has: crates/dc-protocol/src/earbuds/models/. The page is
   crates/dc-app/src/view/brands/earbuds.rs, which draws whatever is on the list of the model, in this order. */
(() => {
  const parts = (l, r, c) => [{ key: "l", label: "Left", pct: l }, { key: "r", label: "Right", pct: r }, { key: "c", label: "Case", pct: c }];
  const MODES = [["off", "off", "Off"], ["transparency", "transparency", "Transparency"], ["nc", "nc", "Noise Cancelling"]];
  const MODE = { off: "Off", transparency: "Transparency", nc: "Noise cancelling" };
  const strip = o => ({ type: "modes", key: "nc", title: "Noise control", value: "nc", options: MODES, words: v => MODE[v] || v, ...o });
  const sw = (key, title, value, sub) => ({ type: "switch", key, title, value, ...(sub ? { sub } : {}) });
  const game = () => sw("game", "Game mode", "off", "Less audio delay, for games");
  const pick = (key, title, value, words) => ({ type: "choice", key, title, value, options: words.map(w => [w, w]) });
  const DROPS = "Only shown: a change drops the connection, and on some models it also changes the sound quality. Change it in the maker's app.";
  const two = () => ({ type: "value", key: "two", title: "Two devices at once", sub: DROPS, value: "Off", words: v => v });
  const ACTIONS = ["Nothing", "Play or pause", "Next track", "Previous track", "Volume up", "Volume down", "Game mode", "Noise control", "Voice assistant"];
  const EAR_TAPS = [...ACTIONS.slice(0, 6), "Voice assistant", "Noise control"], EAR_LONG = [...ACTIONS.slice(0, 6), "Voice assistant", "Noise cancelling on or off", "Game mode"];
  const gestures = (list, long = list) => [["Left", ["Volume down", "Play or pause", "Previous track", long.includes("Noise control") ? "Noise control" : "Voice assistant"]], ["Right", ["Volume up", "Play or pause", "Next track", "Next track"]]]
    .map(([side, now]) => ({ title: side + " earbud", rows: ["single tap", "double tap", "triple tap", "touch and hold"].map((g, i) => pick(side + i, `${side} ${g}`, now[i], i < 2 ? list : long)) }));
  // 1MORE has two of the four gestures.
  const MORE_ACTIONS = ["Nothing", "Play or pause", "Next track", "Previous track", "Volume up", "Volume down", "Voice assistant"];
  const twoTaps = () => [["Left", ["Play or pause", "Previous track"]], ["Right", ["Play or pause", "Next track"]]]
    .map(([side, now]) => ({ title: side + " earbud", rows: ["double tap", "triple tap"].map((g, i) => pick(side + i, `${side} ${g}`, now[i], MORE_ACTIONS)) }));
  const note = names => `Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: ${names}. They come from the maker's own app. A change counts only when the earbuds confirm it.`;
  /* The older Pixel Buds and Beats over the serial port (2026-12-29). */
  const LOUD = "The volume follows the noise around you", BOTH = "Changing it also turns attention alerts on";
  /* JBL with Airoha's chips (2026-12-29): the words of the other JBL page. */
  const JBL_MODES = [["off", "off", "Off"], ["talk", "transparency", "TalkThru"], ["ambient", "transparency", "Ambient Aware", "Ambient"], ["nc", "nc", "Noise Cancelling"]];
  const JBL_MODE = { off: "Off", talk: "TalkThru", ambient: "Ambient Aware", nc: "Noise cancelling" };
  /* The equalizer of the person's own (2027-01-01): what is sent is never read back, so the sliders are a draft. */
  const EQ_HZ = ["50 Hz", "160 Hz", "350 Hz", "800 Hz", "1.6 kHz", "2.8 kHz", "4.6 kHz", "8 kHz", "12 kHz", "17 kHz"];
  const EQ_NOTE = "These earbuds do not say what their equalizer is, so Device Center shows no curve as theirs and cannot put an older one back. The sliders start at the maker's standard curve.";
  const ownEq = () => [{ title: "Your own equalizer", rows: EQ_HZ.map((hz, i) => ({ type: "slider", key: "eq" + i, title: hz, value: 0, min: -6, max: 6, step: 1, words: v => (v > 0 ? "+" : "") + v + " dB" })) },
    { title: "", rows: [{ type: "sendcurve", key: "curve" }] }];
  /* The sliders keep the curve that was sent. */
  const SENT = Object.fromEntries([2, 1, 0, 0, 0, 0, 0, 1, 2, 2].map((v, i) => ["eq" + i, String(v)]));
  /* TOZO and 1MORE say their curve: a slider is sent when let go, and the curve from before can be put back. */
  const READ_HZ = ["31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"];
  const readEq = () => [{ title: "Your own equalizer", rows: READ_HZ.map((hz, i) => ({ type: "slider", key: "rq" + i, title: hz, value: [2, 1, 0, 0, 0, 0, 0, 0.5, 1, 1.5][i], min: -5, max: 5, step: 0.5, words: v => (v > 0 ? "+" : "") + v + " dB" })) },
    { title: "", rows: [{ type: "backcurve", key: "back" }] }];
  const READ_NOTE = "The sliders show what the earbuds last said. As far as we know, nobody has tried this on this model yet.";
  const A = "peats", B = "peatsclip", C = "earfun", D = "more", E = "az100";
  KIT.brand({
    group: "SOUNDPEATS and EarFun settings",
    devices: [
      { id: A, name: "Ridge Buds", model: "SOUNDPEATS H3", brand: "SOUNDPEATS", cls: "earbuds", tone: "#e0702f", parts: parts(80, 75, 47), about: { firmware: "0.4.9" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip(), pick("kind", "Noise cancelling", "Standard", ["Standard", "Indoor", "Outdoor", "Traffic"]), pick("in", "Transparency lets in", "Standard", ["Voices", "Standard"])] },
          { title: "Sound", rows: [game()] },
          { title: "Controls", rows: [sw("touch", "Touch controls", "on")] }, ...gestures(ACTIONS),
          { title: "Device", rows: [two()] }, ...ownEq()], note: EQ_NOTE }) },
      { id: B, name: "Coast Clips", model: "SOUNDPEATS POP Clip", brand: "SOUNDPEATS", cls: "earbuds", tone: "#2f8fe0", parts: parts(64, 66, 90), about: { firmware: "0.8.7" },
        page: () => ({ groups: [
          { title: "Sound", rows: [game(), sw("movie", "Movie mode", "off"), sw("dyn", "Dynamic equalizer", "on")] },
          ...gestures(ACTIONS.filter(a => a !== "Noise control"))],
          note: note("game mode, movie mode, dynamic equalizer, gestures") }) },
      { id: C, name: "Harbour Buds", model: "EarFun Air Pro 4", brand: "EarFun", cls: "earbuds", tone: "#3aa37a", parts: parts(91, 88, 35), about: { firmware: "1.2.6" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip(), pick("kind", "Noise cancelling", "Adaptive", ["Standard", "Balanced", "Adaptive", "Adapts to your ear", "Against wind"]), pick("in", "Transparency lets in", "Standard", ["Standard", "Everything"])] },
          { title: "Sound", rows: [game(), pick("mic", "Microphone", "Automatic", ["Automatic", "Left", "Right"])] },
          { title: "Controls", rows: [sw("ear", "In-ear detection", "on")] }, ...gestures(EAR_TAPS, EAR_LONG),
          { title: "Device", rows: [{ ...two(), sub: "Only shown: on this model a change restarts the earbuds or also changes the sound quality. Change it in the maker's app." }, pick("off", "Automatic power off", "Never", ["After 5 min", "After 10 min", "After 30 min", "After 60 min", "After 120 min", "Never"])] }],
          note: note("noise control, noise cancelling, transparency lets in, game mode, in-ear detection, microphone, automatic power off, gestures") }) },
      { id: "tozo", name: "Fern Buds", model: "TOZO NC9", brand: "TOZO", cls: "earbuds", tone: "#3aa37a", parts: parts(85, 80, 60), about: { firmware: "1.4.2" },
        page: () => ({ groups: [...readEq()], note: READ_NOTE }) },
      { id: D, name: "Cedar Buds", model: "1MORE PistonBuds PRO Q30", brand: "1MORE", cls: "earbuds", tone: "#c9a227", parts: parts(72, 70, 55), about: { firmware: "1.2.1a" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [pick("nc", "Noise control", "Adaptive", ["Off", "Adaptive", "Strong noise cancelling", "Mild noise cancelling", "Against wind", "Transparency"])] },
          { title: "Sound", rows: [pick("eq", "Equalizer preset", "Studio", ["Studio", "Less bass", "More bass", "Acoustic", "Classical", "Podcast", "Deep", "Electronic", "Hip-hop", "Lounge", "Pop", "Loud", "Custom"]), game(), sw("spatial", "Spatial audio", "off")] },
          ...twoTaps(),
          { title: "Device", rows: [{ ...two(), sub: "Only shown: a change restarts the earbuds. Change it in the maker's app." }] }],
          note: note("spatial audio") }) },
      { id: E, name: "Quartz Buds", model: "Technics EAH-AZ100", brand: "Technics", cls: "earbuds", tone: "#8d8f98", parts: parts(80, 82, 66), about: {},
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip(), sw("adapt", "Adaptive noise cancelling", "off"), pick("in", "Transparency lets in", "Everything", ["Everything", "Voices, and the music stops"])] },
          { title: "Sound", rows: [pick("eq", "Equalizer preset", "Direct", ["Direct", "More bass", "Vocal", "Custom", "More treble", "Dynamic", "Super bass", "Custom 2", "Custom 3"]), pick("delay", "Audio delay", "Automatic", ["Automatic", "Music: fewer gaps", "Video: less delay"])] },
          { title: "Device", rows: [pick("off", "Automatic power off", "After 30 min", ["After 5 min", "After 10 min", "After 30 min", "After 60 min", "Never"])] }],
          note: note("equalizer preset, automatic power off") }) },
      { id: "pixela", name: "Meadow Buds", model: "Pixel Buds A-Series", brand: "Google", cls: "earbuds", tone: "#5b8c5a", parts: parts(80, 75, 90), about: { firmware: "5.6.7" },
        page: () => ({ groups: [
          { title: "Sound", rows: [sw("adapt", "Adaptive Sound", "on", LOUD), sw("boost", "Bass boost", "off"), pick("bass", "Bass", "+2", ["-1", "0", "+1", "+2", "+3", "+4"]), sw("loud", "Loudness compensation", "on")] },
          { title: "Controls", rows: [sw("ear", "In-ear detection", "on"), sw("touch", "Touch controls", "on")] }],
          note: note("adaptive sound, bass boost, bass, loudness compensation, in-ear detection, touch controls") }) },
      { id: "pixel20", name: "Prairie Buds", model: "Pixel Buds (2020)", brand: "Google", cls: "earbuds", tone: "#5b8c5a", parts: parts(70, 72, 40), about: { firmware: "5.6.7" },
        page: () => ({ groups: [
          { title: "Sound", rows: [sw("adapt", "Adaptive Sound", "off", LOUD), sw("boost", "Bass boost", "on")] },
          { title: "Controls", rows: [sw("ear", "In-ear detection", "on"), sw("touch", "Touch controls", "on"), sw("share", "Sharing detection", "on", "Each earbud keeps its own volume while two people listen. Needs in-ear detection")] },
          { title: "Sounds around you", rows: [sw("alerts", "Attention alerts", "on", "The earbuds listen for the sounds below"),
            sw("baby", "Alert for a crying baby", "on", BOTH), sw("dog", "Alert for a barking dog", "off", BOTH), sw("siren", "Alert for sirens", "on", BOTH)] }],
          note: note("adaptive sound, bass boost, in-ear detection, touch controls, sharing detection, attention alerts, alert for a crying baby, alert for a barking dog, alert for sirens") }) },
      { id: "beatsfit", name: "Gym Buds", model: "Powerbeats Pro 2", brand: "Beats", cls: "earbuds", tone: "#b8860b", parts: [{ key: "one", label: "Earbuds", pct: 77 }], about: {},
        page: () => ({ groups: [
          { title: "Noise control", rows: [sw("one", "Noise cancelling with one earbud", "off")] },
          { title: "Controls", rows: [{ type: "value", key: "ear", title: "In-ear detection", value: "On", sub: "It is not certain how these earbuds take this change" }] },
          { title: "Device", rows: [sw("case", "Case sounds", "on")] }],
          note: note("noise cancelling with one earbud, case sounds") }) },
      /* Shokz (2027-01-01): the same page; only the switch and choice rows are new. */
      { id: "shokzpro", name: "Lane Buds", model: "OpenFit Pro by Shokz", brand: "Shokz", cls: "earbuds", tone: "#e0702f", parts: parts(80, 80, 55), about: { firmware: "1.0.0" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip({ options: MODES.filter(m => m[0] !== "transparency") })] },
          { title: "Sound", rows: [sw("spatial", "Spatial audio", "off"), pick("delay", "Audio delay", "Standard", ["Standard", "Low delay", "Steadier link"])] },
          { title: "Controls", rows: [sw("ear", "In-ear detection", "on")] }],
          note: note("noise control, spatial audio, in-ear detection, audio delay") }) },
      { id: "shokzdots", name: "Dot Buds", model: "OpenDots 2 by Shokz", brand: "Shokz", cls: "earbuds", tone: "#e0702f", parts: parts(70, 60, 90), about: { firmware: "1.0.0" },
        page: () => ({ groups: [
          { title: "Sound", rows: [sw("spatial", "Spatial audio", "on"), sw("mono", "Both channels in one earbud", "off")] },
          { title: "Controls", rows: [sw("ear", "In-ear detection", "on"), sw("swap", "Wear either earbud in either ear", "on")] },
          { title: "Device", rows: [sw("drop", "Alert when an earbud drops", "off")] }],
          note: note("spatial audio, in-ear detection, drop alert, both channels in one earbud, either earbud in either ear") }) },
      { id: "shokzair", name: "Air Buds", model: "OpenFit Air by Shokz", brand: "Shokz", cls: "earbuds", tone: "#e0702f", parts: parts(90, 90, 40), about: { firmware: "1.0.0" },
        page: () => ({ groups: [
          { title: "Controls", rows: [sw("mistouch", "Ignore touches while fitting", "on"), sw("hold", "Hold to change the volume", "off")] }],
          note: note("ignoring touches while fitting, hold to change the volume") }) },
      { id: "shokzmeet", name: "Desk Phones", model: "OpenMeet2 by Shokz", brand: "Shokz", cls: "headphones", tone: "#e0702f", parts: [{ key: "one", label: "Headphones", pct: 70 }], about: { firmware: "1.0.0" },
        page: () => ({ groups: [
          { title: "Device", rows: [sw("keys", "Button sounds", "on"), sw("busy", "Busy light", "on"), sw("refuse", "Refuse calls", "off"), sw("muted", "Reminder while muted", "on"), sw("lift", "Lift the microphone to mute", "on")] }],
          note: note("button sounds, busy light, refusing calls, mute reminder, lift to mute") }) },
      { id: "jblbuds", name: "Alley Buds", model: "JBL Live Buds 3", brand: "JBL", cls: "earbuds", tone: "#e0702f", parts: parts(80, 75, 63), about: { firmware: "v8.1.5" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip({ options: JBL_MODES, words: v => JBL_MODE[v] || v })] },
          { title: "Sound", rows: [sw("spatial", "Spatial audio", "off"), sw("voice", "VoiceAware", "off", "You hear your own voice in a call")] },
          { title: "Device", rows: [pick("prompts", "Voice prompts", "Voice", ["Voice", "Tones"]), pick("off", "Automatic power off", "After 30 min", ["Never", "After 30 min", "After 60 min", "After 120 min"])] }],
          note: note("noise control, spatial audio, VoiceAware, voice prompts, automatic power off") }) },
      { id: "jbltune", name: "Alley Phones", model: "JBL Tune 770NC", brand: "JBL", cls: "headphones", tone: "#e0702f", parts: [{ key: "one", label: "Headphones", pct: 60 }], about: { firmware: "v2.3.0" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip({ value: "ambient", options: JBL_MODES, words: v => JBL_MODE[v] || v })] },
          { title: "Sound", rows: [sw("voice", "VoiceAware", "off", "You hear your own voice in a call")] },
          { title: "Device", rows: [pick("prompts", "Voice prompts", "Tones", ["Voice", "Tones"])] }],
          note: note("noise control, VoiceAware, voice prompts") }) }],
    scenes: {
      "peats": ["Settings", { dev: A }],
      "peats-mode-wait": ["Mode waiting", { dev: A, f: { nc: "nc>off" } }],
      "peats-mode-failed": ["Mode not confirmed", { dev: A, f: { nc: "nc!off" } }],
      "peats-mode-unrec": ["Mode not recognised", { dev: A, f: { nc: "unrecognised value (0x07)" } }],
      "peats-reading": ["Reading", { dev: A, f: { "kit.state": "reading" } }],
      "peats-noanswer": ["No answer", { dev: A, f: { "kit.state": "noanswer" } }],
      "peats-lost": ["Link lost", { dev: A, f: { "kit.link": "stale" } }],
      "peats-eq": ["Own equalizer", { dev: A }],
      "peats-eq-wait": ["Curve being sent", { dev: A, f: { "curve.send": "wait", ...SENT } }],
      "peats-eq-sent": ["Curve sent", { dev: A, f: { "curve.send": "sent=+2 +1 0 0 0 0 0 +1 +2 +2 dB", ...SENT } }],
      "peats-eq-cut": ["Link dropped while sending", { dev: A, f: { "curve.send": "cut", ...SENT } }],
      "tozo-eq": ["Curve read back, with Put back", { dev: "tozo" }],
      "peats-clip": ["No noise control, not tried", { dev: B }],
      "earfun": ["EarFun Air Pro 4, not tried", { dev: C }],
      "more": ["1MORE PistonBuds PRO Q30: more than five modes", { dev: D }],
      "az100": ["Technics EAH-AZ100", { dev: E }],
      "pixel-a": ["Pixel Buds A-Series", { dev: "pixela" }],
      "pixel-a-wait": ["Its bass waiting", { dev: "pixela", f: { bass: "+2>+4" } }],
      "pixel-2020": ["Pixel Buds of 2020: alerts", { dev: "pixel20" }],
      "beats-serial": ["Beats over the serial port (Windows and macOS)", { dev: "beatsfit" }],
      "jbl-airoha": ["JBL with Airoha's chip: Live Buds 3", { dev: "jblbuds" }],
      "jbl-airoha-wait": ["Its mode waiting", { dev: "jblbuds", f: { nc: "nc>talk" } }],
      "jbl-tune": ["Tune 770NC", { dev: "jbltune" }],
      "shokz-pro": ["Shokz OpenFit Pro", { dev: "shokzpro" }],
      "shokz-dots": ["Shokz OpenDots 2", { dev: "shokzdots" }],
      "shokz-air": ["Shokz OpenFit Air", { dev: "shokzair" }],
      "shokz-meet": ["Shokz OpenMeet2", { dev: "shokzmeet" }]
    }
  });
})();
