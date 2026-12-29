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
    words: v => v ? `${v > 0 ? "+" : "-"}${(Math.abs(v) / 2).toFixed(1)} dB` : "0 dB" })),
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
        { title: "Sound", rows: [JABRA.eq()], note: JABRA.EQ_NOTE },
        { title: "Controls", rows: [JABRA.pause()] }] }) },
    { id: "jabra75", name: "Track Buds", model: "Jabra Elite 7 Active", brand: "Jabra", tone: "#8e8e93", about: { firmware: "2.0.0" },
      parts: [{ key: "l", label: "Left", pct: null }, { key: "r", label: "Right", pct: null }, { key: "case", label: "Case", pct: 100 }],
      page: () => ({ readOnly: "Device Center only reads this model. Change these in the Jabra Sound+ app.", groups: [
        { title: "Noise control", rows: [{ type: "value", key: "nc", title: "Noise control", value: "Noise Cancelling" }] },
        { title: "Sound", rows: [{ type: "value", key: "eq", title: "EQ preset", value: "Neutral" }], note: JABRA.EQ_NOTE }] }) },
    { id: "jabraname", name: "Desk Headset", model: "Jabra Evolve2 85", brand: "Jabra", cls: "headphones", tone: "#8e8e93",
      parts: [{ key: "one", label: "Headphones", pct: null }],
      page: () => ({ readOnly: "Change its settings in the Jabra Sound+ app.", groups: [{ title: "Settings", rows: [
        { type: "reason", text: "Device Center knows the Jabra Evolve2 85 by name only, so it sends it nothing and shows neither its battery nor its settings." }] }] }) },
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
    "jabra-read": ["Elite 7 Active: only read", { dev: "jabra75" }],
    "jabra-name": ["Known by name only", { dev: "jabraname" }],
    "jabra-other": ["Another product than the name says", { dev: "jabraother", f: { "model.read": "none:the device calls itself Jabra Elite 8 Active but answers product id 11846, which is not that model's, so nothing more is sent to it" } }]
  }
});
