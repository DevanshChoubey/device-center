/* Sennheiser: demo devices and scenes of the settings page (gap G137). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. What each model has is dc-api's (docs/sennheiser-id-audit.md, "Models"). */
const SENN = {
  onOff: (key, title, value, sub, more) => ({ type: "switch", key, title, sub, value, ...more }),
  /* The level is one dial on the headphones; they ignore it while adaptive is on (dc-api `transparency_level_ignored`). */
  level: (f, dial) => ({ type: "slider", key: "level", title: "Transparency level", value: 30, min: 0, max: 100, words: v => `${v}%`,
    sub: dial ? "0% is full noise cancelling, 100% is full transparency" : "",
    locked: dial && f("adaptive") === "on" ? "Turn off Adaptive noise cancelling to change this" : "" }),
  wind: auto => ({ type: "choice", key: "wind", title: "Anti-wind", value: "max", options: [["off", "Off"], ["max", "Max"], ...(auto ? [["auto", "Auto"]] : [])] }),
  power: () => ({ type: "choice", key: "power", title: "Auto power off", sub: "Turns off after this long without use", value: "15",
    options: [["never", "Never"], ["15", "15 minutes"], ["30", "30 minutes"], ["60", "1 hour"]] }),
  gain: v => `${v > 0 ? "+" : v < 0 ? "-" : ""}${Math.floor(Math.abs(v) / 10)}.${Math.abs(v) % 10} dB`,
  band: (n, value) => ({ type: "slider", key: `band${n}`, title: `Equalizer band ${n}${n === 1 ? " (lowest)" : n === 5 ? " (highest)" : ""}`, value, min: -60, max: 60, words: v => SENN.gain(+v) }),
  /* Nothing read: one row names the equalizer, and one the list of devices. */
  unread: () => fv("kit.link") === "off" || !["ok", "", "earlier"].includes(fv("kit.state")),
  bands: () => SENN.unread() || fv("kit.model") === "noeq" ? [{ type: "value", key: "eq", title: "Equalizer", value: "" }]
    : [20, 0, -5, 0, 15].map((v, i) => SENN.band(i + 1, v)),
  /* The Connection page's approved words for a list of hosts. */
  hosts: () => { const st = fv("kit.model"); return { title: "Connected devices", note: "The list comes from the headphones. Device Center only reads it. Connect or disconnect the others from those devices.",
    rows: SENN.unread() ? [{ type: "value", key: "hosts", title: "Connected devices", value: "" }] : st === "nohosts" ? [{ type: "value", title: "Connected devices", value: "None" }]
      : [{ type: "value", key: "host0", title: "Work laptop", value: "Connected" }, { type: "value", key: "host1", title: "Unnamed device", value: "Not connected" }] }; },
  HEARD: "The equalizer and bass boost are heard only while the headphones' sound mode is the equalizer.",
  /* Settings that the maker's own files opened (approved 2026-12-26 by the coordinator, under the owner's delegation). */
  smart: () => SENN.onOff("smart", "Smart pause", "on", "Playback pauses when you take the earbuds off"),
  answer: () => SENN.onOff("answer", "Auto answer", "off", "Calls are answered when you put the earbuds on"),
  sidetone: max => ({ type: "choice", key: "side", title: "Sidetone", sub: "Hear yourself on calls", value: "1", options: [["0", "Off"], ...Array.from({ length: max }, (_, i) => [`${i + 1}`, `${i + 1}`])] }),
  nobody: what => `Every setting shows what the ${what === "sidetone" ? "headphones" : "earbuds"} last confirmed. As far as we know, nobody has tried these changes on this model yet: ${what}. A change counts only when the ${what === "sidetone" ? "headphones" : "earbuds"} confirm it.`,
  /* Opened 2026-12-29: the same rows as other brands have. */
  mode: () => ({ type: "choice", key: "mode", title: "Sound mode", sub: "Speech clarity makes voices clearer; the equalizer is not heard then", value: "eq", options: [["eq", "Equalizer"], ["speech", "Speech clarity"]] }),
  codec: value => ({ type: "value", title: "Codec", value }),
  latency: () => SENN.onOff("latency", "Low latency", "off", "Less delay between picture and sound"),
  prompts: () => ({ type: "choice", key: "prompts", title: "Voice prompts", sub: "What you hear when something changes", value: "voice", options: [["off", "Off"], ["tones", "Tones"], ["voice", "Voice and tones"]] }),
  touch: () => SENN.onOff("touch", "Touch controls", "on", "Off, taps do nothing"),
  spare: () => SENN.onOff("spare", "Battery protection", "on", "The battery charges more slowly and not to the full, so that it lasts longer"),
  steps: () => ({ type: "choice", key: "steps", title: "Transparency level", value: "50", options: [["1", "Low"], ["50", "Medium"], ["100", "High"]] }),
  /* What each tap does (2026-12-29): the functions that the maker's app has for that tap on that model. */
  tap: (key, title, value, options) => ({ type: "choice", key, title, value, options: options.map(o => [o]) }),
  TAPS: ["Play or pause", "Next track", "Previous track", "Noise cancelling", "Transparency", "Voice assistant", "Nothing"],
  HOLD: ["Volume up", "Volume down", "Noise cancelling", "Transparency", "Voice assistant", "Nothing"],
  each: rows => ({ title: "What each tap does", rows }),
  taps: lock => ["Left", "Right"].flatMap(side => [["one tap", "Play or pause"], ["two taps", "Next track"], ["three taps", "Previous track"]].map(([t, v], i) =>
    SENN.tap(`${side}${i}`, `${side}, ${t}`, v, lock && i === 2 ? [...SENN.TAPS.slice(0, -1), "Lock the touch controls", "Nothing"] : SENN.TAPS))
    .concat(SENN.tap(`${side}hold`, `${side}, touch and hold`, side === "Left" ? "Volume down" : "Volume up", lock ? [...SENN.HOLD.slice(0, -1), "Lock the touch controls", "Nothing"] : SENN.HOLD))),
  sportTaps: f => ["Left", "Right"].flatMap(side => [["two taps", "Next track"], ["three taps", "Previous track"]].map(([t, v], i) => ({ ...SENN.tap(`${side}${i}`, `${side}, ${t}`, fv("kit.model") === "kept" && side === "Right" && i ? "Bass boost" : v,
      ["Play or pause", "Next track", "Previous track", "Noise cancelling or transparency", "Voice assistant", "Lock the touch controls", "Nothing"]),
      locked: fv("kit.model") === "kept" && side === "Right" && i ? "Change this tap in the Sennheiser app first: this app cannot go back to what it does now" : "" }))
    .concat(SENN.tap(`${side}hold`, `${side}, touch and hold`, side === "Left" ? "Volume down" : "Volume up", ["Volume up", "Volume down"]))),
  /* The settings with a few values of the Momentum 3 and the PXC 550s (2026-12-29). A setting of the director's sound waits for that sound. */
  pick: (key, title, value, options, sub, more) => ({ type: "choice", key, title, sub, value, options: options.map(o => [o]), ...more }),
  director: f => { const more = { locked: f("sound") === "Director" ? "" : "Choose the sound preset Director to change this" }; return [
    SENN.pick("boost", "Boost", "Off", ["Off", "Rumble", "Thump", "Voice"], "", more), SENN.pick("far", "Virtual speakers", "Medium", ["Off", "Near", "Medium", "Far"], "How far away the sound seems", more),
    SENN.pick("reverb", "Reverb", "Low", ["Off", "Low", "Medium", "High"], "", more), SENN.onOff("loud", "Dynamic loudness", "off", "Evens out loud and quiet parts", more)]; },
  language: value => SENN.pick("lang", "Language of the voice", value, ["English", "German", "French", "Spanish", "Chinese", "Japanese", "Russian", "Korean"]),
  READ_ONLY: "Not confirmed on this model yet, so Device Center only shows it"
};
KIT.brand({
  group: "Sennheiser settings",
  devices: [
    { id: "senn", name: "Studio Over-Ears", model: "Momentum 4 Wireless", brand: "Sennheiser", cls: "headphones", tone: "#8e8e93",
      parts: [{ key: "one", label: "Headphones", pct: 90 }],
      page: (d, f) => ({ groups: [
        { title: "Noise control", rows: [
          SENN.onOff("nc", "Noise cancelling", "on"), SENN.onOff("adaptive", "Adaptive noise cancelling", "off"),
          SENN.onOff("tr", "Transparency", "off", "Outside sound comes through"), SENN.level(f, true),
          SENN.onOff("trpause", "Pause in transparency", "off", "Playback pauses while transparency is on"), SENN.wind(true)] },
        { title: "Sound", rows: [SENN.mode(), SENN.onOff("bass", "Bass boost", "off"), ...SENN.bands(), SENN.codec("aptX HD")],
          note: SENN.HEARD },
        { title: "Controls", rows: [
          SENN.onOff("worn", "On-head detection", "on", "Without it, smart pause, auto answer and auto power off may stop working"),
          SENN.onOff("smart", "Smart pause", "on", "Playback pauses when you take the headphones off"),
          SENN.onOff("answer", "Auto answer", "off", "Calls are answered when you put the headphones on"),
          SENN.onOff("comfort", "Comfort call", "off", "Some outside sound comes through during calls"), SENN.sidetone(4), SENN.prompts(), SENN.touch(), SENN.power()] },
        SENN.hosts()], note: SENN.nobody("sidetone") }) },
    { id: "sennbuds", name: "Park Buds", model: "Momentum True Wireless 4", brand: "Sennheiser", tone: "#8e8e93",
      parts: [{ key: "l", label: "Left", pct: 80 }, { key: "r", label: "Right", pct: 75 }, { key: "case", label: "Case", pct: 60 }],
      page: (d, f) => ({ groups: [
        { title: "Noise control", rows: [
          { type: "value", title: "Noise mode", value: f("tr") === "on" ? "Transparency" : f("nc") === "on" ? "Noise cancelling" : "Off" },
          SENN.onOff("nc", "Noise cancelling", "on", f("tr") === "on" && f("nc") === "on" ? "Not heard: Transparency is on" : "", { locked: f("tr") === "on" && f("nc") === "off" ? "Turn off Transparency to change this" : "" }),
          SENN.onOff("tr", "Transparency", "off", "Outside sound comes through. While on, it wins over noise cancelling"), SENN.level(f, false),
          SENN.onOff("trpause", "Pause in transparency", "off", "Playback pauses while transparency is on"), SENN.wind(false)] },
        { title: "Sound", rows: [SENN.mode(), SENN.onOff("bass", "Bass boost", "off"), ...SENN.bands(), SENN.latency(), SENN.codec("AAC")], note: SENN.HEARD },
        { title: "Controls", rows: [
          SENN.onOff("worn", "In-ear detection", "on", "", { readOnly: SENN.READ_ONLY }),
          SENN.smart(), SENN.answer(), SENN.sidetone(2), SENN.prompts(), SENN.touch(), SENN.power(), SENN.spare()] }, SENN.each(SENN.taps(true))], note: SENN.nobody("pause in transparency, smart pause, auto answer, sidetone, sound mode, voice prompts, touch controls, low latency, battery protection, taps") }) },
    /* Steps instead of a dial, and how light a tap may be. */
    { id: "sennsport", name: "Track Buds", model: "Momentum Sport", brand: "Sennheiser", tone: "#8e8e93",
      parts: [{ key: "l", label: "Left", pct: 80 }, { key: "r", label: "Right", pct: 75 }, { key: "case", label: "Case", pct: 60 }],
      page: (d, f) => ({ groups: [
        { title: "Noise control", rows: [
          { type: "value", title: "Noise mode", value: f("tr") === "on" ? "Transparency" : f("nc") === "on" ? "Noise cancelling" : "Off" },
          SENN.onOff("nc", "Noise cancelling", "on"), SENN.onOff("tr", "Transparency", "off", "Outside sound comes through. While on, it wins over noise cancelling"), SENN.steps(),
          SENN.onOff("trpause", "Pause in transparency", "off", "Playback pauses while transparency is on"), SENN.wind(false)] },
        { title: "Sound", rows: [SENN.mode(), SENN.onOff("bass", "Bass boost", "off"), ...SENN.bands(), SENN.codec("AAC")], note: SENN.HEARD },
        { title: "Controls", rows: [SENN.smart(), SENN.answer(), SENN.sidetone(2), SENN.prompts(),
          { type: "choice", key: "tap", title: "Tap sensitivity", sub: "High takes a light tap", value: "mid", options: [["high", "High"], ["mid", "Medium"], ["low", "Low"]] }, SENN.power(), SENN.spare()] }, SENN.each(SENN.sportTaps(f))],
        note: SENN.nobody("pause in transparency, smart pause, auto answer, sidetone, auto power off, transparency level, sound mode, equalizer, bass boost, voice prompts, battery protection, tap sensitivity, taps") }) },
    /* Only what the Momentum 4 does not have is drawn. */
    { id: "senn5", name: "Living Room Cans", model: "Momentum 5 Wireless", brand: "Sennheiser", cls: "headphones", tone: "#8e8e93",
      parts: [{ key: "one", label: "Headphones", pct: 90 }],
      page: () => ({ groups: [
        { title: "Sound", rows: [SENN.mode(), SENN.onOff("immersive", "Immersive audio", "on", "Sound comes from around you"),
          SENN.onOff("tracking", "Head tracking", "off", "Immersive audio stays in its place when you turn your head"), SENN.codec("None")] },
        { title: "Controls", rows: [SENN.prompts(), SENN.touch(), SENN.power(), SENN.spare()] }] }) },
    { id: "sennold", name: "Court Buds", model: "Momentum True Wireless 3", brand: "Sennheiser", tone: "#8e8e93",
      parts: [{ key: "l", label: "Left", pct: 80 }, { key: "r", label: "Right", pct: 75 }, { key: "case", label: "Case", pct: 60 }],
      /* `kit.model: "none"`: a model without settings. None is left; the app still has the state. */
      page: (d, f) => fv("kit.model") !== "none" ? { groups: [
        { title: "Noise control", rows: [
          { type: "value", title: "Noise mode", value: f("tr") === "on" ? "Transparency" : f("nc") === "on" ? "Noise cancelling" : "Off" },
          SENN.onOff("nc", "Noise cancelling", "on"), SENN.onOff("tr", "Transparency", "off", "Outside sound comes through. While on, it wins over noise cancelling"), SENN.steps(),
          SENN.onOff("trpause", "Pause in transparency", "off", "Playback pauses while transparency is on")] },
        { title: "Sound", rows: [SENN.mode(), SENN.latency(), SENN.codec("SBC")] },
        { title: "Controls", rows: [SENN.smart(), SENN.answer(), SENN.prompts(), SENN.touch(), SENN.power()] }, SENN.each(SENN.taps(false))], note: SENN.nobody("noise cancelling, transparency, pause in transparency, smart pause, auto answer, auto power off, transparency level, sound mode, voice prompts, touch controls, low latency, taps") }
        : ({ readOnly: "Change them in the Sennheiser app.", groups: [{ title: "Settings", rows: [
        { type: "reason", text: "Settings are not confirmed on the Momentum True Wireless 3 yet, so Device Center only shows its battery." }] }] }) },
    /* The older headphones, which have few settings. The name says which one it is, so the page has them at once. */
    { id: "sennhd", name: "Bus Cans", model: "HD 450BT", brand: "Sennheiser", cls: "headphones", tone: "#8e8e93",
      parts: [{ key: "one", label: "Headphones", pct: 85 }],
      page: () => ({ groups: [{ title: "Sound", rows: [SENN.mode()] }, { title: "Controls", rows: [SENN.sidetone(2)] }],
        note: "Every setting shows what the headphones last confirmed. As far as we know, nobody has tried these changes on this model yet: sound mode, sidetone. A change counts only when the headphones confirm it." }) },
    /* Two that speak a language of their own (2026-12-29). */
    { id: "sennm3", name: "Train Cans", model: "Momentum 3 Wireless", brand: "Sennheiser", cls: "headphones", tone: "#8e8e93",
      parts: [{ key: "one", label: "Headphones", pct: 85 }],
      page: () => ({ groups: [
        { title: "Noise control", rows: [SENN.pick("place", "Noise cancelling", "Outdoors", ["Off", "Airplane", "Outdoors", "Home"], "What it is made for. It can be changed only while the switch on the headphones is on")] },
        { title: "Sound", rows: [SENN.codec("AAC")] },
        { title: "Controls", rows: [SENN.onOff("smart", "Smart pause", "on", "Playback pauses when you take the headphones off"), SENN.prompts(), SENN.language("English")] }],
        note: "Every setting shows what the headphones last confirmed. As far as we know, nobody has tried these changes on this model yet: noise cancelling, smart pause, voice prompts, language of the voice. A change counts only when the headphones confirm it." }) },
    { id: "sennpxc", name: "Plane Cans", model: "PXC 550-II", brand: "Sennheiser", cls: "headphones", tone: "#8e8e93",
      parts: [{ key: "one", label: "Headphones", pct: 60 }],
      page: (d, f) => ({ groups: [
        { title: "Noise control", rows: [SENN.pick("ncmode", "Noise cancelling", "Adaptive", ["Off", "On", "Adaptive"])] },
        { title: "Sound", rows: [SENN.pick("sound", "Sound preset", "Movie", ["Neutral", "Club", "Movie", "Speech", "Director"], "Director has settings of its own"), ...SENN.director(f)] },
        { title: "Controls", rows: [SENN.onOff("smart", "Smart pause", "off", "Playback pauses when you take the headphones off"), SENN.onOff("calls", "Call enhancement", "on", "Makes voices on calls clearer"),
          { ...SENN.prompts(), value: "tones" }, SENN.language("German")] }],
        note: "Every setting shows what the headphones last confirmed. As far as we know, nobody has tried these changes on this model yet: noise cancelling, sound preset, boost, virtual speakers, reverb, dynamic loudness, call enhancement, smart pause, voice prompts, language of the voice. A change counts only when the headphones confirm it." }) },
    /* Listed before it said which model it is (kit.model: "reading", or "unknown" for an id no table has). */
    { id: "sennfam", name: "Desk Phones", model: "Sennheiser headphones or earbuds", brand: "Sennheiser", tone: "#8e8e93",
      parts: [{ key: "one", label: "Headphones", pct: null }],
      page: () => ({ readOnly: fv("kit.model") === "unknown" ? "Nothing is read or changed on a model Device Center does not know." : "The settings depend on the model, which the device names after it connects.",
        groups: [{ title: "Settings", rows: [fv("kit.model") === "reading" ? { type: "value", title: "Model", value: typeof sk === "undefined" ? "" : sk(120, 12, 6) } : { type: "value", key: "model", title: "Model", value: "" }] }] }) }
  ],
  scenes: {
    "senn": ["Momentum 4", { dev: "senn" }],
    "senn-adaptive": ["Adaptive on: level off", { dev: "senn", f: { adaptive: "on" } }],
    "senn-wait": ["Change waiting", { dev: "senn", f: { nc: "on>off" } }],
    "senn-wind-wait": ["Anti-wind waiting", { dev: "senn", f: { wind: "max>auto" } }],
    "senn-failed": ["Change not confirmed", { dev: "senn", f: { nc: "on!off" } }],
    "senn-reading": ["First read in flight", { dev: "senn", f: { "kit.state": "reading" } }],
    "senn-noanswer": ["No answer", { dev: "senn", f: { "kit.state": "noanswer" } }],
    "senn-busy": ["Another app holds the channel", { dev: "senn", f: { "kit.state": "busy" } }],
    "senn-earlier": ["Values from earlier", { dev: "senn", f: { "kit.state": "earlier" } }],
    "senn-lost": ["Connection lost", { dev: "senn", f: { "kit.link": "stale" } }],
    "senn-eq-refused": ["Equalizer not read (old firmware)", { dev: "senn", f: { "kit.model": "noeq", "eq.read": "noanswer" } }],
    "senn-nohosts": ["Empty list of devices", { dev: "senn", f: { "kit.model": "nohosts" } }],
    "senn-buds": ["Momentum True Wireless 4", { dev: "sennbuds" }],
    "senn-buds-covered": ["Transparency over noise cancelling", { dev: "sennbuds", f: { tr: "on" } }],
    "senn-buds-lock": ["Transparency on, noise cancelling off", { dev: "sennbuds", f: { tr: "on", nc: "off" } }],
    "senn-tw3": ["Momentum True Wireless 3", { dev: "sennold" }],
    "senn-sport": ["Momentum Sport: steps and taps", { dev: "sennsport" }],
    "senn-tap-wait": ["A tap waiting", { dev: "sennbuds", f: { Lefthold: "Volume down>Voice assistant" } }],
    "senn-tap-kept": ["A tap this app could not put back", { dev: "sennsport", f: { "kit.model": "kept" } }],
    "senn-5": ["Momentum 5: immersive audio", { dev: "senn5" }],
    "senn-hd450": ["HD 450BT, an older one", { dev: "sennhd" }],
    "senn-m3": ["Momentum 3", { dev: "sennm3" }],
    "senn-m3-failed": ["Its noise cancelling kept", { dev: "sennm3", f: { place: "Outdoors!Airplane" } }],
    "senn-pxc": ["PXC 550-II: the director's settings wait", { dev: "sennpxc" }],
    "senn-pxc-director": ["The sound Director", { dev: "sennpxc", f: { sound: "Director" } }],
    "senn-none": ["Model without settings (none is left)", { dev: "sennold", f: { "kit.model": "none" } }],
    "senn-model-reading": ["Model being read", { dev: "sennfam", f: { "kit.model": "reading" } }],
    "senn-model-noanswer": ["Model not answered", { dev: "sennfam", f: { "model.read": "noanswer" } }],
    "senn-model-unknown": ["Model not known", { dev: "sennfam", f: { "kit.model": "unknown", "model.read": "none:device-center does not know the model id XYZ1, so nothing is read" } }],
    "senn-model-off": ["Not connected, model not known", { dev: "sennfam", f: { "kit.link": "off", "kit.state": "noanswer" } }]
  }
});
