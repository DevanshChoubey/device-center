/* Gaming headsets with a USB dongle: demo devices and scenes of the settings page (gap G152). The format is described over pageKit
   in ../index.html; "dongle" there says what is different for a headset that is no Bluetooth device. Values are fictional. What each
   model has is dc-api's (docs/headset-id-audit.md, "Models"). */
const HEADSET = {
  one: (pct, more) => [{ key: "one", label: "Headset", pct, ...more }],
  nova: () => ({ groups: [
    { title: "Microphone", rows: [HEADSET.levels()] },
    { title: "Game and chat", rows: [{ type: "value", key: "balance", title: "Balance", value: "Game 100% · Chat 60%", sub: "Turn the dial on the headset to change it" }] },
    { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "5", "10", "15", "30", "45", "60", "75", "90"])] }] }),
  levels: () => ({ type: "choice", key: "side", title: "Hear your own voice", sub: "Also called sidetone or microphone monitoring", value: "1",
    options: [["0", "Off"], ["1", "Low"], ["2", "Medium"], ["3", "High"]] }),
  loud: () => ({ type: "slider", key: "side", title: "Hear your own voice", sub: "Also called sidetone or microphone monitoring", value: 30, min: 0, max: 100, words: v => v === "0" ? "Off" : `${v} of 100` }),
  timer: (value, minutes) => ({ type: "choice", key: "timer", title: "Turn off when not used", sub: "Minutes until an unused headset switches itself off", value,
    options: minutes.map(m => [m, m === "0" ? "Never" : m]), words: m => m === "0" ? "Never" : m === "1" ? "1 minute" : `${m} minutes` }),
  no: (title, text) => ({ type: "value", title, value: null, sub: text }),
  /* Sidetone of a headset whose loudest level is max. */
  own: (value, max) => ({ ...HEADSET.loud(), value, min: 0, max, words: v => v === "0" ? "Off" : `${v} of ${max}` }),
  /* Others changed these settings on a real one of the model, but nobody with this app: dc-api's words, after the usual line. */
  untried: "Every setting shows what the headset last confirmed. It is read once a minute. Others have changed these settings on this model, but nobody has yet with Device Center. A change counts only when the headset confirms it.",
  /* The balance of game and chat as a slider: g is all game, c all chat, m the middle. */
  mix: (value, max, step) => ({ type: "slider", key: "mix", title: "Balance", sub: "Left is more game, right is more chat", value, min: 0, max, step,
words: v => +v === max / 2 ? "Even" : `${+v < max / 2 ? "Game" : "Chat"} +${Math.abs(v - max / 2) / step}` }),
  inzone: { timer: ["0", "5", "10", "15", "30", "60", "180"],
    noise: () => ({ type: "modes", key: "noise", title: "Noise control", value: "nc", options: [["off", "off", "Off"], ["nc", "nc", "Noise cancelling"], ["ambient", "transparency", "Ambient sound"]] }),
    level: f => ({ type: "slider", key: "ambient", title: "Ambient sound level", value: 10, min: 1, max: 20, words: v => `${v} of 20`, locked: f("noise") === "ambient" ? "" : "Only while ambient sound is on" }),
    voices: f => ({ type: "switch", key: "voices", title: "Focus on voices", sub: "Lets voices through more than other sounds", value: "off", locked: f("noise") === "ambient" ? "" : "Only while ambient sound is on" }),
    prompts: () => ({ type: "switch", key: "prompts", title: "Voice prompts", value: "on" }) }
};
KIT.brand({
  group: "Gaming headsets with a USB dongle",
  devices: [
    { id: "hsnova", name: "SteelSeries Arctis Nova 7 Gen 2", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(80), page: HEADSET.nova },
    { id: "hsnovacharging", name: "SteelSeries Arctis Nova 7 Gen 2", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(80, { charging: true }), page: HEADSET.nova },
    { id: "hsold", name: "SteelSeries Arctis Nova 7 or 7X", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(null, { word: "Normal" }),
      page: () => ({ readOnly: "This headset does not say what it is set to, so a change could not be checked. Change it in the maker's app.", groups: [
        { title: "Game and chat", rows: [{ type: "value", key: "balance", title: "Balance", value: "Game 100% · Chat 100%" }] }] }) },
    { id: "hslogi", name: "Logitech G733", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { word: "High" }),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.loud()] },
        { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "2", "5", "10", "15", "30"])] }] }) },
    { id: "hslogilow", name: "Logitech G733", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { word: "Low" }),
      page: () => D.hslogi && KIT.pages.hslogi ? KIT.pages.hslogi() : { groups: [] } },
    { id: "hslogicharging", name: "Logitech G733", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { note: "charging, level not reported while charging" }),
      page: () => D.hslogi && KIT.pages.hslogi ? KIT.pages.hslogi() : { groups: [] } },
    { id: "hsprox", name: "Logitech PRO X Wireless", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { word: "High" }),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.loud()] },
        { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "2", "5", "10", "15", "30"])] }] }) },
    { id: "hsvoid", name: "Corsair Void Elite Wireless", model: "Headset with a USB dongle", brand: "Corsair", cls: "headphones", dongle: true, tone: "#d9b62c",
      parts: HEADSET.one(62),
      page: () => ({ readOnly: "Device Center only reads the battery of this model.", groups: [{ title: "Settings", rows: [
        HEADSET.no("Hear your own voice", "What is known about changing it on this model is contradictory, so Device Center does not try."),
        HEADSET.no("Turn off when not used", "How to change it on this model is not known.")] }] }) },
    { id: "hscloud", name: "HyperX Cloud III S Wireless", model: "Headset with a USB dongle", brand: "HyperX", cls: "headphones", dongle: true, tone: "#d64545",
      parts: HEADSET.one(97),
      page: (d, f) => ({ groups: [
        { title: "Microphone", rows: [{ type: "choice", key: "side", title: "Hear your own voice", sub: "Also called sidetone or microphone monitoring", value: fv("kit.model") === "unsaid" ? "unsaid" : "1", options: [["0", "Off"], ["1", "On"]],
          words: v => ({ unsaid: "the headset says it only after a change", 0: "Off", 1: "On" })[v] }] },
        { title: "Power", rows: [HEADSET.timer("20", ["10", "20", "30"])] }] }) },
    { id: "hsalpha", name: "HyperX Cloud Alpha Wireless", model: "Headset with a USB dongle", brand: "HyperX", cls: "headphones", dongle: true, tone: "#d64545",
      parts: HEADSET.one(54),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.no("Hear your own voice", "How to change it on this model is not confirmed yet.")] },
        { title: "Power", rows: [HEADSET.timer("20", ["0", "10", "20", "30"])] }] }) },
    { id: "hsmaxwell", name: "Audeze Maxwell 2", model: "Headset with a USB dongle", brand: "Audeze", cls: "headphones", dongle: true, tone: "#8a8f98",
      parts: HEADSET.one(83),
      page: () => ({ note: HEADSET.untried, groups: [
        { title: "Microphone", rows: [HEADSET.own(5, 31), { type: "choice", key: "filter", title: "Noise filter", sub: "Keeps sounds around you out of your microphone", value: "2", options: [["0", "Off"], ["1", "Low"], ["2", "High"]] }] },
        { title: "Sound", rows: [{ type: "choice", key: "eq", title: "Equalizer", sub: "The sound presets kept in the headset", value: "3",
          options: ["Audeze", "Treble Boost", "Bass Boost", "Immersive", "Competition", "Footsteps", "Preset 1", "Preset 2", "Preset 3", "Preset 4"].map((n, i) => [`${i + 1}`, n]) }] },
        { title: "Power", rows: [HEADSET.no("Turn off when not used", "How to change it on this model is not confirmed yet.")] }] }) },
    { id: "hsh9", name: "Sony INZONE H9 II", model: "Headset with a USB dongle", brand: "Sony", cls: "headphones", dongle: true, tone: "#7a6ff0",
      parts: HEADSET.one(74),
      page: (d, f) => ({ note: HEADSET.untried, groups: [
        { title: "Noise control", rows: [HEADSET.inzone.noise(), HEADSET.inzone.level(f), HEADSET.inzone.voices(f)] },
        { title: "Microphone", rows: [HEADSET.own(3, 10)] },
        { title: "Game and chat", rows: [HEADSET.mix(50, 100, 10)] },
        { title: "When it is switched on", rows: [
          { type: "choice", key: "startnoise", title: "Noise control", value: "3", options: [["0", "Off"], ["1", "Noise cancelling"], ["2", "Ambient sound"], ["3", "As it was"]] },
          { type: "choice", key: "startbt", title: "Bluetooth", value: "2", options: [["0", "Off"], ["1", "On"], ["2", "As it was"]] }] },
        { title: "Voice prompts", rows: [HEADSET.inzone.prompts()] },
        { title: "Power", rows: [HEADSET.timer("30", HEADSET.inzone.timer)] }] }) },
    { id: "hsinbuds", name: "Sony INZONE Buds", model: "Headset with a USB dongle", brand: "Sony", cls: "earbuds", dongle: true, tone: "#7a6ff0",
      parts: [{ key: "l", label: "Left", pct: 82 }, { key: "r", label: "Right", pct: 79 }, { key: "c", label: "Case", pct: 55 }],
      page: (d, f) => ({ note: `The level of the case is from when an earbud was last put in. ${HEADSET.untried}`, groups: [
        { title: "Noise control", rows: [HEADSET.inzone.noise(), HEADSET.inzone.level(f), HEADSET.inzone.voices(f)] },
        { title: "Microphone", rows: [HEADSET.own(3, 10)] },
        { title: "Game and chat", rows: [HEADSET.mix(50, 100, 10)] },
        { title: "Voice prompts", rows: [HEADSET.inzone.prompts()] },
        { title: "Power", rows: [HEADSET.timer("15", ["0", "15"])] }] }) },
    { id: "hsh5", name: "Sony INZONE H5", model: "Headset with a USB dongle", brand: "Sony", cls: "headphones", dongle: true, tone: "#7a6ff0",
      parts: HEADSET.one(61, { charging: true }),
      page: () => ({ readOnly: "Device Center only reads the battery of this model.", groups: [{ title: "Settings", rows: [
        HEADSET.no("Hear your own voice", "How to change it on this model is not confirmed yet."),
        HEADSET.no("Turn off when not used", "How to change it on this model is not known.")] }] }) },
    { id: "hsv2hs", name: "Razer BlackShark V2 HyperSpeed", model: "Headset with a USB dongle", brand: "Razer", cls: "headphones", dongle: true, tone: "#44c553",
      parts: HEADSET.one(68, { charging: false }),
      page: () => ({ note: HEADSET.untried, groups: [
        { title: "Microphone", rows: [HEADSET.own(6, 15)] },
        { title: "Sound", rows: [{ type: "choice", key: "eq", title: "Equalizer", sub: "The sound presets kept in the headset", value: "7", options: [["0", "Flat"], ["7", "Game"], ["8", "Music"], ["9", "Movie"], ["255", "Custom"]] }] },
        { title: "Calls", rows: [{ type: "switch", key: "dnd", title: "Block Bluetooth calls", sub: "Calls on your phone do not interrupt the game", value: "off" }] },
        { title: "Light on the dongle", rows: [{ type: "choice", key: "light", title: "Shows", value: "1", options: [["0", "Nothing"], ["1", "Connection"], ["2", "Battery"], ["3", "Warnings"]] }] },
        { title: "Power", rows: [HEADSET.timer("15", ["0", "15", "30", "45", "60"])] }] }) }
  ],
  scenes: {
    "headset": ["Arctis Nova 7 Gen 2", { dev: "hsnova" }],
    "headset-charging": ["Charging", { dev: "hsnovacharging" }],
    "headset-side-wait": ["Sidetone waiting", { dev: "hsnova", f: { side: "1>3" } }],
    "headset-side-failed": ["Sidetone not confirmed", { dev: "hsnova", f: { side: "1!3" } }],
    "headset-timer-wait": ["Timer waiting", { dev: "hsnova", f: { timer: "30>60" } }],
    "headset-timer-failed": ["Timer not confirmed", { dev: "hsnova", f: { timer: "30!60" } }],
    "headset-reading": ["First read in flight", { dev: "hsnova", f: { "kit.state": "reading" } }],
    "headset-off": ["Headset off, dongle plugged in", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "off" } }],
    "headset-off-new": ["Headset off, nothing read yet", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "offnew" } }],
    "headset-noanswer": ["No answer", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "noanswer" } }],
    "headset-failed": ["The system reports an error", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "failed" } }],
    "headset-unplugged": ["Dongle unplugged", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "unplugged" } }],
    "headset-noaccess": ["No access to the dongle", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "noaccess" } }],
    "headset-noaccess-battery": ["No access, battery from Linux", { dev: "hsvoid", f: { "kit.dongle": "noaccess" } }],
    "headset-steps": ["Nova 7, first firmware: read only", { dev: "hsold" }],
    "headset-logitech": ["Logitech G733: battery in words", { dev: "hslogi" }],
    "headset-logitech-low": ["Logitech G733: battery low", { dev: "hslogilow" }],
    "headset-logitech-charging": ["Logitech G733: charging, no level", { dev: "hslogicharging" }],
    "headset-logitech-wait": ["Logitech G733: level waiting", { dev: "hslogi", f: { side: "30>60" } }],
    "headset-prox": ["PRO X Wireless: sidetone and timer", { dev: "hsprox" }],
    "headset-corsair": ["Corsair Void Elite: battery only", { dev: "hsvoid" }],
    "headset-hyperx": ["Cloud III S: on or off, no Never", { dev: "hscloud" }],
    "headset-alpha": ["Cloud Alpha Wireless: timer only", { dev: "hsalpha" }],
    "headset-maxwell2": ["Maxwell 2: noise filter, no timer", { dev: "hsmaxwell" }],
    "headset-maxwell2-seems-off": ["Maxwell 2 on Linux, headset off", { dev: "hsmaxwell", f: { "kit.link": "off", "kit.dongle": "seemsoff" } }],
    "headset-inzone-h9": ["INZONE H9 II", { dev: "hsh9" }],
    "headset-inzone-h9-ambient": ["INZONE H9 II: ambient sound", { dev: "hsh9", f: { noise: "ambient" } }],
    "headset-inzone-h9-wait": ["INZONE H9 II: noise control waiting", { dev: "hsh9", f: { noise: "nc>ambient" } }],
    "headset-inzone-h9-failed": ["INZONE H9 II: balance not confirmed", { dev: "hsh9", f: { mix: "50!70" } }],
    "headset-inzone-buds": ["INZONE Buds: three batteries", { dev: "hsinbuds" }],
    "headset-inzone-h5": ["INZONE H5: battery only", { dev: "hsh5" }],
    "headset-razer": ["BlackShark V2 HyperSpeed", { dev: "hsv2hs" }],
    "headset-home-low": ["Home: headset battery low", { view: "home", dev: "hslogilow" }],
    "headset-home-failed": ["Home: change not confirmed", { view: "home", dev: "hsnova", f: { side: "1!3" } }],
    "headset-hyperx-unsaid": ["Cloud III S that does not answer for its sidetone", { dev: "hscloud", f: { "kit.model": "unsaid", side: "unsaid" } }]
  }
});
