/* Jabra: demo devices and scenes of the settings page (gap G146). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. What each model has is dc-api's (docs/jabra-id-audit.md, "Models"). */
const JABRA = {
  buds: [{ key: "l", label: "Left", pct: 80 }, { key: "r", label: "Right", pct: 85 }, { key: "case", label: "Case", pct: 90 }],
  modes: value => ({ type: "modes", key: "nc", title: "Noise control", value, options: [["off", "off", "Off"], ["hear", "transparency", "HearThrough"], ["nc", "nc", "Noise Cancelling"]] }),
  level: () => ({ type: "slider", key: "level", title: "HearThrough level", sub: "How much outside sound HearThrough lets in", value: 3, min: 0, max: 4, words: v => `${v} of 4` }),
  /* "custom" is a curve that is none of the presets, made in the Jabra app. */
  eq: () => ({ type: "choice", key: "eq", title: "EQ preset", sub: "Choosing one also turns the equalizer on", value: fv("kit.model") === "custom" ? "custom" : "neutral",
    options: [["neutral", "Neutral"], ["bass", "Bass boost"], ["smooth", "Smooth"], ["speech", "Speech"], ["treble", "Treble boost"], ["energize", "Energize"]],
    words: v => ({ custom: "custom curve", neutral: "Neutral", bass: "Bass boost", smooth: "Smooth", speech: "Speech", treble: "Treble boost", energize: "Energize" })[v] }),
  /* The five bands of the Elite 8 Active (2026-12-29): one step is half a decibel; the middle three go to 6 dB, the others to 7.5. */
  bands: () => ["180 Hz", "750 Hz", "3 kHz", "12 kHz", "Highest"].map((title, i) => ({ type: "slider", key: `b${i}`, title, value: 0, min: i % 4 ? -12 : -15, max: i % 4 ? 12 : 15,
    words: v => +v ? `${v > 0 ? "+" : "-"}${(Math.abs(v) / 2).toFixed(1)} dB` : "0 dB" })),
  /* Bands the earbuds say themselves, with how far each goes in decibels (2026-12-29). `now` is the gain of each in half decibels. */
  ownBands: (hz, most, now = [0, 0, 0, 0, 0]) => hz.map((title, i) => ({ type: "slider", key: `b${i}`, title, value: Math.round(now[i] * 2), min: -2 * most[i], max: 2 * most[i],
    words: v => +v ? `${v > 0 ? "+" : "-"}${(Math.abs(+v === Math.round(now[i] * 2) ? now[i] : v / 2)).toFixed(1)} dB` : "0 dB" })),
  soundOf: (value, bands) => ({ title: "Sound", rows: [{ ...JABRA.eq(), sub: undefined, value }, ...bands], note: "Device Center cannot tell whether the equalizer of the earbuds is on." }),
  pause: () => ({ type: "switch", key: "pause", title: "Pause when taken out", sub: "Pauses the music when you take an earbud out. Needs in-ear detection", value: "off" }),
  /* The settings with a few values that a recording of a real Elite 8 Active has (2026-12-28). */
  pick: (key, title, value, options, sub) => ({ type: "choice", key, title, sub, value, options: options.map(o => [o]) }),
  sw: (key, title, value, sub) => ({ type: "switch", key, title, sub, value }),
  press: () => [JABRA.pick("cycle", "Noise control button", "All three", ["All three", "HearThrough and off", "HearThrough and noise cancelling"], "What a press of the button goes through"),
    JABRA.sw("one", "HearThrough with one earbud", "off", "Turns on by itself while you wear only one"),
    JABRA.pick("music", "Music during HearThrough", "Plays on", ["Plays on", "Muted"]), JABRA.pick("say", "Announcements", "Voice", ["Voice", "Tones", "None"])],
  calls: () => ({ title: "Calls", rows: [JABRA.pick("side", "Hear your own voice in calls", "4", ["Off", "1", "2", "3", "4", "5", "6"]),
    JABRA.pick("callsound", "Sound of calls", "Neutral", ["Neutral", "Bass", "Treble"]),
    JABRA.sw("callvol", "Adaptive call volume", "on", "Follows the noise around you, so calls can get louder by themselves"),
    JABRA.sw("answer", "Answer by putting an earbud in", "off", "Needs in-ear detection"), JABRA.sw("mute", "Mute by taking an earbud out", "off", "Needs in-ear detection"),
    JABRA.sw("remind", "Reminder while muted", "off")] }),
  /* What the forms of the maker's app have for the other models (2026-12-29). */
  untried: what => `Every setting shows what the ${what || "earbuds"} last confirmed. As far as we know, nobody has tried a change on this model yet. A change counts only when the ${what || "earbuds"} confirm it.`,
  sleepLong: () => ({ title: "Battery", rows: [JABRA.pick("sleep", "Turn off when not used", "30 minutes", ["Never", "15 minutes", "30 minutes", "1 hour", "2 hours", "4 hours", "6 hours", "8 hours"])] }),
  sound: note => ({ title: "Sound", rows: [JABRA.eq(), ...JABRA.bands()], note: note || JABRA.EQ_NOTE }),
  battery: () => ({ title: "Battery", rows: [JABRA.pick("sleep", "Turn off when not used", "30 minutes", ["Never", "15 minutes", "30 minutes", "1 hour", "2 hours"])] }),
  EQ_NOTE: "The earbuds do not say whether their equalizer is on."
};
KIT.brand({
  group: "Jabra settings",
  devices: [
    { id: "jabra", name: "Peak Buds", model: "Jabra Elite 8 Active", brand: "Jabra", tone: "#8e8e93", parts: JABRA.buds, about: { firmware: "4.6.0" },
      page: () => ({ groups: [
        { title: "Noise control", rows: [JABRA.modes("nc"), JABRA.level(), { type: "switch", key: "wind", title: "Reduce wind", sub: "Less wind noise outdoors", value: "on" }] },
        { title: "Sound", rows: [JABRA.eq(), ...JABRA.bands()], note: JABRA.EQ_NOTE },
        { title: "Controls", rows: [
          { type: "switch", key: "inear", title: "In-ear detection", sub: "Notices when you take an earbud out", value: "on" },
          JABRA.pause(), ...JABRA.press()] }, JABRA.calls(), JABRA.battery()] }) },
    { id: "jabra10", name: "Office Buds", model: "Jabra Elite 10", brand: "Jabra", tone: "#8e8e93", parts: JABRA.buds, about: { firmware: "4.6.0" },
      page: () => ({ groups: [
        { title: "Noise control", rows: [JABRA.modes("hear"), JABRA.level()] },
        JABRA.sound(),
        { title: "Controls", rows: [{ type: "switch", key: "inear", title: "In-ear detection", sub: "Notices when you take an earbud out", value: "on" }, JABRA.pause(), JABRA.press()[0], JABRA.press()[3]] },
        { title: "Calls", rows: JABRA.calls().rows.filter(x => x.key !== "callvol") }, JABRA.battery()],
        note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried a change on this model yet, except noise control, the HearThrough level, the equalizer presets and the pause when taken out. A change counts only when the earbuds confirm it." }) },
    { id: "jabra75", name: "Track Buds", model: "Jabra Elite 7 Active", brand: "Jabra", tone: "#8e8e93", about: { firmware: "2.0.0" },
      parts: [{ key: "l", label: "Left", pct: null }, { key: "r", label: "Right", pct: null }, { key: "case", label: "Case", pct: 100 }],
      page: () => ({ note: JABRA.untried(), groups: [
        { title: "Noise control", rows: [JABRA.modes("nc")] }, JABRA.sound(),
        { title: "Controls", rows: [{ type: "switch", key: "inear", title: "In-ear detection", sub: "Notices when you take an earbud out", value: "on" }, JABRA.pause(), JABRA.press()[0], JABRA.press()[3]] },
        { title: "Calls", rows: JABRA.calls().rows.filter(x => x.key !== "callvol") }, JABRA.battery()] }) },
    /* Earbuds from before the noise command: HearThrough is a setting of its own, and the curve can be one we do not know. */
    { id: "jabra65", name: "Old Buds", model: "Jabra Elite 65t", brand: "Jabra", tone: "#8e8e93", about: { firmware: "2.40.1" },
      parts: [{ key: "l", label: "Left", pct: null }, { key: "r", label: "Right", pct: null }, { key: "case", label: "Case", pct: 70 }],
      page: () => ({ note: JABRA.untried(), groups: [
        { title: "Noise control", rows: [JABRA.pick("hear", "HearThrough", "With music", ["Off", "With music", "Without music"], "Whether you still hear your music while it is on"),
          JABRA.pick("hearlevel", "HearThrough level", "4", ["1", "2", "3", "4", "5", "6"])] },
        fv("kit.model") === "curve" ? { title: "Sound", rows: [{ type: "value", key: "eq", title: "EQ preset", value: "—", sub: "The equalizer of this device is laid out in a way Device Center does not know." }] } : JABRA.sound(),
        { title: "Controls", rows: [JABRA.sw("apart", "Pause when the earbuds are apart", "on")] },
        { title: "Calls", rows: [JABRA.calls().rows[0], JABRA.calls().rows[1], JABRA.sw("caller", "Say who is calling", "off")] }] }) },
    { id: "jabraheadset", name: "Desk Headset", model: "Jabra Evolve2 85", brand: "Jabra", cls: "headphones", tone: "#8e8e93", about: { firmware: "1.3.8" },
      parts: [{ key: "one", label: "Headphones", pct: 75 }],
      page: () => ({ note: JABRA.untried("headphones"), groups: [
        { title: "Noise control", rows: [JABRA.pick("older", "Noise control", "Noise cancelling", ["Off", "Noise cancelling", "HearThrough", "HearThrough with music"]),
          JABRA.pick("hearlevel", "HearThrough level", "3", ["1", "2", "3", "4", "5", "6", "7"])] },
        JABRA.sound("The headphones do not say whether their equalizer is on."),
        { title: "Controls", rows: [JABRA.sw("inear", "Wear detection", "on", "Notices when you take the headphones off"),
          JABRA.sw("pause", "Pause when taken off", "on", "Pauses the music when you take the headphones off"), JABRA.press()[3], JABRA.sw("clicks", "Button sounds", "on")] },
        { title: "Calls", rows: [JABRA.calls().rows[0], JABRA.calls().rows[1], JABRA.sw("mute", "Mute by taking the headphones off", "off", "Needs wear detection"), JABRA.sw("remind", "Reminder while muted", "on"),
          JABRA.sw("ring", "Ring in the headset", "on"), JABRA.sw("light", "Busy light", "on", "Shows others that you are in a call")] },
        JABRA.sleepLong()] }) },
    /* Seven models speak another protocol and list what they have (2026-12-29): a row is there only for what is listed. */
    { id: "jabragaia", name: "Gym Buds", model: "Jabra Elite 5", brand: "Jabra", tone: "#8e8e93", parts: JABRA.buds, about: { firmware: "—" },
      page: () => ({ note: JABRA.untried(), groups: [
        { title: "Noise control", rows: [JABRA.pick("modes3", "Noise control", "Noise cancelling", ["Off", "Noise cancelling", "HearThrough"]), JABRA.level()] },
        JABRA.soundOf("neutral", JABRA.ownBands(["100 Hz", "400 Hz", "1.5 kHz", "4 kHz", "9 kHz"], [6, 6, 6, 6, 6])),
        { title: "Controls", rows: [{ type: "switch", key: "inear", title: "In-ear detection", sub: "Notices when you take an earbud out", value: "on" }, JABRA.pause(), JABRA.press()[0], JABRA.press()[2]] },
        { title: "Calls", rows: [JABRA.sw("voice", "Hear your own voice in calls", "on"), JABRA.sw("answer", "Answer by putting an earbud in", "off", "Needs in-ear detection"),
          JABRA.sw("mute", "Mute by taking an earbud out", "off", "Needs in-ear detection")] }] }) },
    { id: "jabrafew", name: "Bus Buds", model: "Jabra Elite 3", brand: "Jabra", tone: "#8e8e93", about: { firmware: "—" },
      parts: [{ key: "l", label: "Left", pct: 60 }, { key: "r", label: "Right", pct: 65 }, { key: "case", label: "Case", pct: 70 }],
      page: () => ({ note: JABRA.untried(), groups: [
        { title: "Noise control", rows: [JABRA.sw("hear", "HearThrough", "on"), { ...JABRA.level(), value: 4 }] },
        JABRA.soundOf("bass", JABRA.ownBands(["80 Hz", "300 Hz", "1 kHz", "3 kHz", "10 kHz"], [6, 6, 6, 6, 10], [3.6, -2, 0, 0, 0])),
        { title: "Controls", rows: [JABRA.pick("music", "Music during HearThrough", "Muted", ["Plays on", "Muted"])] },
        { title: "Calls", rows: [JABRA.sw("voice", "Hear your own voice in calls", "off")] }] }) },
    /* The name is a model's, and the product id it answered is another one's. */
    { id: "jabraother", name: "Renamed Buds", model: "Jabra headphones or earbuds", brand: "Jabra", tone: "#8e8e93",
      parts: [{ key: "l", label: "Left", pct: null }, { key: "r", label: "Right", pct: null }, { key: "case", label: "Case", pct: null }],
      page: () => ({ readOnly: "Nothing is read or changed on a model Device Center does not know.", groups: [{ title: "Settings", rows: [
        { type: "value", key: "model", title: "Model", value: "" }] }] }) }
  ],
  scenes: {
    "jabra": ["Elite 8 Active", { dev: "jabra" }],
    "jabra-extras-wait": ["One of the settings with a few values waiting", { dev: "jabra", f: { side: "4>Off" } }],
    "jabra-wait": ["Mode waiting", { dev: "jabra", f: { nc: "nc>hear" } }],
    "jabra-failed": ["Mode not confirmed", { dev: "jabra", f: { nc: "nc!off" } }],
    "jabra-level-wait": ["Level waiting", { dev: "jabra", f: { level: "3>4" } }],
    "jabra-eq-wait": ["Preset waiting", { dev: "jabra", f: { eq: "neutral>bass" } }],
    "jabra-eq-failed": ["Preset not confirmed", { dev: "jabra", f: { eq: "neutral!bass" } }],
    "jabra-band-wait": ["A band waiting", { dev: "jabra", f: { b0: "0>5" } }],
    "jabra-pause-wait": ["Pause waiting", { dev: "jabra", f: { pause: "off>on" } }],
    "jabra-custom": ["A curve that is no preset", { dev: "jabra", f: { "kit.model": "custom", eq: "custom" } }],
    "jabra-reading": ["First read in flight", { dev: "jabra", f: { "kit.state": "reading" } }],
    "jabra-noanswer": ["No answer", { dev: "jabra", f: { "kit.state": "noanswer" } }],
    "jabra-busy": ["Another app holds the channel", { dev: "jabra", f: { "kit.state": "busy" } }],
    "jabra-lost": ["Connection lost", { dev: "jabra", f: { "kit.link": "stale" } }],
    "jabra-10": ["Elite 10", { dev: "jabra10" }],
    "jabra-7": ["Elite 7 Active", { dev: "jabra75" }],
    "jabra-old": ["Elite 65t: HearThrough of its own", { dev: "jabra65" }],
    "jabra-old-wait": ["HearThrough waiting", { dev: "jabra65", f: { hear: "With music>Off" } }],
    "jabra-curve": ["An equalizer this app does not know", { dev: "jabra65", f: { "kit.model": "curve" } }],
    "jabra-headset": ["Evolve2 85, a headset", { dev: "jabraheadset" }],
    "jabra-headset-failed": ["Its noise control not confirmed", { dev: "jabraheadset", f: { older: "Noise cancelling!HearThrough" } }],
    "jabra-gaia": ["Elite 5: what the earbuds list", { dev: "jabragaia" }],
    "jabra-gaia-wait": ["Its noise control waiting", { dev: "jabragaia", f: { modes3: "Noise cancelling>HearThrough" } }],
    "jabra-gaia-band-wait": ["A band waiting, as far as the earbuds allow", { dev: "jabragaia", f: { b4: "0>12" } }],
    "jabra-gaia-few": ["Elite 3: little is listed", { dev: "jabrafew" }],
    "jabra-other": ["Another product than the name says", { dev: "jabraother", f: { "model.read": "none:the device calls itself Jabra Elite 8 Active but answers product id 11846, which is not that model's, so nothing more is sent to it" } }]
  }
});
