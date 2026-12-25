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
  WIND: "device-center only reads this setting: one source alone shows it changed on this model",
  WEAR: "device-center only reads this setting: the sources disagree on where a change of it is sent",
  EQ_NOTE: "The earbuds do not say whether their equalizer is on."
};
KIT.brand({
  group: "Jabra settings",
  devices: [
    { id: "jabra", name: "Peak Buds", model: "Jabra Elite 8 Active", brand: "Jabra", tone: "#8e8e93", parts: JABRA.buds, about: { firmware: "4.6.0" },
      page: () => ({ groups: [
        { title: "Noise control", rows: [JABRA.modes("nc"), JABRA.level(), { type: "switch", key: "wind", title: "Reduce wind", value: "on", readOnly: JABRA.WIND }] },
        { title: "Sound", rows: [JABRA.eq()], note: JABRA.EQ_NOTE },
        { title: "Controls", rows: [
          { type: "switch", key: "inear", title: "In-ear detection", value: "on", readOnly: JABRA.WEAR },
          { type: "switch", key: "pause", title: "Pause when taken out", sub: "Pauses the music when you take an earbud out. Needs in-ear detection", value: "off" }] }] }) },
    { id: "jabra10", name: "Office Buds", model: "Jabra Elite 10", brand: "Jabra", tone: "#8e8e93", parts: JABRA.buds, about: { firmware: "4.6.0" },
      page: () => ({ groups: [
        { title: "Noise control", rows: [JABRA.modes("hear")] },
        { title: "Sound", rows: [JABRA.eq()], note: JABRA.EQ_NOTE }] }) },
    { id: "jabra75", name: "Track Buds", model: "Jabra Elite Active 75t", brand: "Jabra", tone: "#8e8e93", about: { firmware: "2.0.0" },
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
    "jabra-wait": ["Mode waiting", { dev: "jabra", f: { nc: "nc>hear" } }],
    "jabra-failed": ["Mode not confirmed", { dev: "jabra", f: { nc: "nc!off" } }],
    "jabra-level-wait": ["Level waiting", { dev: "jabra", f: { level: "3>4" } }],
    "jabra-eq-wait": ["Preset waiting", { dev: "jabra", f: { eq: "neutral>bass" } }],
    "jabra-eq-failed": ["Preset not confirmed", { dev: "jabra", f: { eq: "neutral!bass" } }],
    "jabra-pause-wait": ["Pause waiting", { dev: "jabra", f: { pause: "off>on" } }],
    "jabra-custom": ["A curve that is no preset", { dev: "jabra", f: { "kit.model": "custom", eq: "custom" } }],
    "jabra-reading": ["First read in flight", { dev: "jabra", f: { "kit.state": "reading" } }],
    "jabra-noanswer": ["No answer", { dev: "jabra", f: { "kit.state": "noanswer" } }],
    "jabra-busy": ["Another app holds the channel", { dev: "jabra", f: { "kit.state": "busy" } }],
    "jabra-lost": ["Connection lost", { dev: "jabra", f: { "kit.link": "stale" } }],
    "jabra-10": ["Elite 10: no level", { dev: "jabra10" }],
    "jabra-read": ["Elite Active 75t: only read", { dev: "jabra75" }],
    "jabra-name": ["Known by name only", { dev: "jabraname" }],
    "jabra-other": ["Another product than the name says", { dev: "jabraother", f: { "model.read": "none:the device calls itself Jabra Elite 8 Active but answers product id 11846, which is not that model's, so nothing more is sent to it" } }]
  }
});
