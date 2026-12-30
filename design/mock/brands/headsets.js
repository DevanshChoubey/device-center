/* Gaming headsets with a USB dongle: demo devices and scenes of the settings page (gap G152). The format is described over pageKit
   in ../index.html; "dongle" there says what is different for a headset that is no Bluetooth device. Values are fictional. What each
   model has is dc-api's (docs/headset-id-audit.md, "Models"). */
const HEADSET = {
  one: (pct, more) => [{ key: "one", label: "Headset", pct, ...more }],
  virtuosoWarning: "Changing these settings on your Corsair Virtuoso RGB Wireless XT can cause a short pop. Take the headset off first and close iCUE or any other headset control app. The settings were tested on an XT by HeadsetControl. Device Center has not tested them on the headset.",
  virtuosoRecovery: "The headset may still be in settings mode. Device Center will try to restore normal operation.",
  virtuoso: d => {
    const recovering = ["yes", "waiting"].includes(fv("xt.recovery"));
    const row = control => recovering || !isLiveish(d)
      ? { type: "value", title: control.title, sub: control.sub, value: null }
      : control;
    return { noDefaultNote: true, note: recovering || !isLiveish(d) ? "" : "Settings read 14:29.", groups: [
      { title: "Microphone", rows: [row({ type: "slider", key: "side", title: "Sidetone level", sub: "How loudly you hear your own voice", value: 30, min: 0, max: 100, words: v => `${v}%` })] },
      { title: "Power", rows: [row({ type: "slider", key: "timer", title: "Turn off when not used", sub: "Minutes until an unused headset switches itself off", value: 30, min: 0, max: 90,
        words: v => +v === 0 ? "Never" : +v === 1 ? "1 minute" : `${v} minutes` })] },
      { title: "Lights", rows: [row({ type: "choice", key: "light", title: "Light brightness", sub: "Brightness of the headset lights", value: "100", options: [["0", "Off"], ["100", "Full"]] })] }
    ] };
  },
  nova: () => ({ groups: [
    { title: "Microphone", rows: [HEADSET.levels(), HEADSET.mic(7, 1, 7), { type: "choice", key: "mutelight", title: "Light of the muted microphone", value: "3", options: [["0", "Off"], ["1", "Low"], ["2", "Medium"], ["3", "High"]] }] },
    { title: "Game and chat", rows: [{ type: "value", key: "balance", title: "Balance", value: "Game 100% · Chat 60%", sub: "Turn the dial on the headset to change it" }] },
    { title: "Calls", rows: [HEADSET.calls()] },
    { title: "When it is switched on", rows: [{ type: "switch", key: "startbt", title: "Bluetooth", value: "off" }] },
    { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "5", "10", "15", "30", "45", "60", "75", "90"])] },
    { title: "Set on the headset", rows: [{ type: "value", title: "Microphone", value: "On" }] },
    { title: "Equalizer in the headset", note: HEADSET.once, rows: HEADSET.bands("eq", [3, 2, 0, 0, -1.5, 0, 0, 1, 2, 0], 12) },
    { title: "Equalizer for Bluetooth", note: HEADSET.once, rows: HEADSET.bands("eqbt", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 12) },
    { title: "Equalizer of the microphone", note: `${HEADSET.once} As far as we know, nobody has tried the microphone level, the light, Bluetooth and the equalizers on this model yet.`, rows: HEADSET.bands("eqmic", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 12) }] }),
  confirmed: "Every setting shows what the headset last confirmed. It is read once a minute.",
  once: "Read when the headset is switched on, and after a change.",
  db: v => `${+v > 0 ? "+" : ""}${+v} dB`,
  mic: (value, min, max) => ({ type: "slider", key: "miclevel", title: "Microphone level", value, min, max, words: v => `${v} of ${max}` }),
  calls: () => ({ type: "choice", key: "callsound", title: "Game sound during a call", sub: "What the game does while a call over Bluetooth is on", value: "0", options: [["0", "Mixed"], ["1", "Lower"], ["2", "Muted"]] }),
  buttons: (d, f) => ({
    title: "Buttons",
    note: "Each change applies to both 2.4 GHz and Bluetooth. Call controls, holds and triple presses stay the same. Device Center has not tested button changes on this model.",
    rows: [["leftsingle", "Left single press", "73"], ["leftdouble", "Left double press", "182"],
      ["rightsingle", "Right single press", "205"], ["rightdouble", "Right double press", "181"]].map(([key, title, value]) => {
      if (!isLiveish(d) || f("buttons") === "missing")
        return HEADSET.no(title, "Connect both earbuds and check again in about a minute.");
      if (f("buttons") === "failed")
        return HEADSET.no(title, (key === "leftsingle" ? d.name + " did not confirm the change. " : "") + "Check again in about a minute to read the buttons.");
      if (key === "leftsingle" && f("buttons") === "unknown")
        return HEADSET.no(title, "This button’s current action cannot be restored here.");
      return { type: "choice", key, title, value, options: [["205", "Play / pause"], ["233", "Volume up"], ["234", "Volume down"],
        ["181", "Next track"], ["182", "Previous track"], ["81", "Voice assistant"], ["73", "Noise control"],
        ["226", "Mute microphone"], ["83", "Quick Switch"], ["0", "Unassigned"]] };
    })
  }),
  /* Noise control of the later Arctis: one level for each of the two. */
  arctisNoise: (f, ambient) => [{ ...HEADSET.inzone.noise(), options: [["off", "off", "Off"], ["ambient", "transparency", "Ambient sound"], ["nc", "nc", "Noise cancelling"]] },
    { type: "choice", key: "cancel", title: "Noise cancelling level", value: "2", options: [["1", "Low"], ["2", "Medium"], ["3", "High"]], locked: f("noise") === "nc" ? "" : "Only while noise cancelling is on" },
    { ...ambient, locked: f("noise") === "ambient" ? "" : "Only while ambient sound is on" }],
  /* An equalizer: one slider for each band, up to most decibels. They are long, so these groups come last. One line while nothing was read. */
  unread: () => ["offnew", "noanswer", "failed", "noaccess"].includes(fv("kit.dongle")) || fv("kit.state") === "reading",
  bands: (key, gains, most, locked = "", names = ["32 Hz", "64 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"], step = 0.5) =>
    HEADSET.unread() ? [{ type: "value", title: { eq: "Equalizer in the headset", eqbt: "Equalizer for Bluetooth", eqmic: "Equalizer of the microphone" }[key], value: null }] : gains.map((value, n) => ({ type: "slider", key: `${key}${n}`, title: names[n], value, min: -most, max: most, step, words: HEADSET.db, locked })),
  LIGHT: [["0", "Off"], ["1", "White"], ["2", "Red"], ["3", "Orange"], ["4", "Yellow"], ["5", "Green"], ["6", "Cyan"], ["7", "Blue"], ["8", "Purple"], ["9", "All colours in turn"]],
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
    prompts: () => ({ type: "switch", key: "prompts", title: "Voice prompts", value: "on" }),
    language: () => ({ type: "choice", key: "language", title: "Language", value: "0", options: [["0", "English"], ["1", "Japanese"], ["2", "Chinese"]] }) }
};
KIT.brand({
  group: "Gaming headsets with a USB dongle",
  devices: [
    { id: "hsnovapro", name: "SteelSeries Arctis Nova Pro Wireless", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(null, { word: "High" }),
      page: (d, f) => ({ note: `${HEADSET.confirmed} As far as we know, nobody has tried these changes on this model yet. A change counts only when the headset confirms it.`, groups: [
        { title: "Microphone", rows: [HEADSET.levels(), HEADSET.mic(8, 1, 10), { type: "slider", key: "mutelight", title: "Light of the muted microphone", value: 10, min: 1, max: 10, words: v => `${v} of 10` }] },
        { title: "Sound", rows: [{ type: "choice", key: "preset", title: "Equalizer", sub: "The sound presets kept in the headset", value: "4", options: ["Flat", "Bass Boost", "Focus", "Smiley", "Custom", "Apex Legends", "Baldur's Gate 3", "COD MWII", "COD Warzone 2", "Destiny 2", "Diablo IV", "Fortnite", "FPS Footsteps", "GTA V", "Minecraft", "Overwatch 2", "PUBG", "Rainbow Six Siege", "Rocket League"].map((n, i) => [`${i}`, n]) }] },
        { title: "Calls", rows: [HEADSET.calls()] },
        { title: "When it is switched on", rows: [{ type: "switch", key: "startbt", title: "Bluetooth", value: "on" }] },
        { title: "Line-out", rows: [{ type: "choice", key: "lineout", title: "Used for", sub: "Speakers, or a mix for a stream", value: "2", options: [["1", "Speakers"], ["2", "Stream"]] },
          ...[["smain", "Computer", 100], ["saux", "Aux", 40], ["smic", "Microphone", 0]].map(([key, title, value]) => ({ type: "slider", key, title, value, min: 0, max: 100, words: v => `${v} of 100` }))] },
        { title: "Screen of the base", note: HEADSET.once, rows: [{ type: "slider", key: "bright", title: "Brightness", value: 8, min: 1, max: 10, words: v => `${v} of 10` },
          { type: "choice", key: "dark", title: "Goes dark after", value: "2", options: [["0", "Never"], ["1", "1 minute"], ["2", "5 minutes"], ["3", "10 minutes"], ["4", "15 minutes"], ["5", "30 minutes"], ["6", "60 minutes"]] },
          { type: "choice", key: "homescreen", title: "Shows", value: "0", options: [["0", "Detailed"], ["1", "Simple"]] }] },
        { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "5", "10", "15", "30", "60"]), { type: "value", title: "Battery in the base", value: "Full" }] },
        { title: "Set on the headset", rows: [{ type: "value", title: "Noise control", value: "Noise cancelling" }, { type: "value", title: "Ambient sound level", value: "5 of 10" }, { type: "value", title: "Microphone", value: "On" }] },
        { title: "Equalizer in the headset", rows: HEADSET.bands("eq", [3, 2, 0, 0, -1.5, 0, 0, 1, 2, 0], 10, f("preset") === "4" ? "" : "Only while the equalizer is on Custom", ["31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"]) }] }) },
    /* It says all but the rows of try-it.js, which are below its page. */
    { id: "hselite", name: "SteelSeries Arctis Nova Pro Omni", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(87),
      page: (d, f) => ({ note: `${HEADSET.confirmed} As far as we know, nobody has tried these changes on this model yet. A change counts only when the headset confirms it.`, groups: [
        { title: "Noise control", rows: HEADSET.arctisNoise(f, { type: "slider", key: "ambient", title: "Ambient sound level", value: 5, min: 1, max: 10, words: v => `${v} of 10` }) },
        { title: "Microphone", rows: [{ type: "slider", key: "mutelight", title: "Light of the muted microphone", value: 10, min: 1, max: 10, words: v => `${v} of 10` }] },
        { title: "Calls", rows: [HEADSET.calls()] },
        { title: "When it is switched on", rows: [{ type: "switch", key: "startbt", title: "Bluetooth", value: "on" }] },
        { title: "Screen of the base", note: HEADSET.once, rows: [{ type: "slider", key: "bright", title: "Brightness", value: 10, min: 1, max: 10, words: v => `${v} of 10` },
          { type: "choice", key: "dark", title: "Goes dark after", value: "5", options: [["0", "Never"], ["1", "1 minute"], ["2", "5 minutes"], ["3", "10 minutes"], ["4", "15 minutes"], ["5", "30 minutes"], ["6", "60 minutes"]] },
          { type: "choice", key: "homescreen", title: "Shows", value: "1", options: [["0", "Detailed"], ["1", "Simple"]] }] },
        { title: "Power", rows: [HEADSET.timer("10", ["0", "1", "5", "10", "15", "30", "60"]), { type: "value", title: "Battery in the base", value: "64 %" }] },
        { title: "Set on the headset", rows: [{ type: "value", title: "Microphone", value: "On" }] }] }) },
    /* The same page; below it one row more than on an Omni. */
    { id: "hselitetwo", name: "SteelSeries Arctis Nova Elite", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(87), page: (d, f) => KIT.pages.hselite(d, f) },
    { id: "hsgamebuds", name: "SteelSeries Arctis GameBuds", model: "Earbuds with a USB dongle", brand: "SteelSeries", cls: "earbuds", dongle: true, tone: "#e8743b",
      parts: [{ key: "l", label: "Left", pct: 80 }, { key: "r", label: "Right", pct: 78 }],
      page: (d, f) => ({ note: `${HEADSET.confirmed} As far as we know, nobody has tried these other settings on this model yet. A change counts only when the headset confirms it.`, groups: [
        { title: "Noise control", rows: HEADSET.arctisNoise(f, { type: "choice", key: "ambient", title: "Ambient sound level", value: "6", options: [["3", "Low"], ["6", "Medium"], ["10", "High"]] }) },
        { title: "In the ear", rows: [{ type: "switch", key: "wear", title: "In-ear detection", sub: "Over Bluetooth, what plays is paused when you take an earbud out", value: "on" }] },
        HEADSET.buttons(d, f),
        { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "5", "10", "15", "30", "45", "60", "75", "90"])] }] }) },
    { id: "hsg933", name: "Logitech G933", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { word: "High" }),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.loud()] },
        { title: "Lights", note: HEADSET.once, rows: [{ type: "choice", key: "strips", title: "Strips", value: "7", options: HEADSET.LIGHT }, { type: "choice", key: "logo", title: "Logo", value: "9", options: HEADSET.LIGHT }] },
        { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "2", "5", "10", "15", "30"])] },
        { title: "Equalizer in the headset", note: HEADSET.once, rows: HEADSET.bands("eq", [0, 0, 1, 2, 4, 5, 4, 4, 2, 1], 12, "", undefined, 1) }] }) },
    { id: "hsnova", name: "SteelSeries Arctis Nova 7 Gen 2", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(80), page: HEADSET.nova },
    { id: "hsnova5", name: "SteelSeries Arctis Nova 5 or 5X", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(76), page: () => ({ note: "Every setting shows what the headset last confirmed. It is asked for them when it is switched on and after a change, and once a minute only for its battery and the balance, because asking often can make it crackle.", groups: [
        { title: "Microphone", rows: [HEADSET.own(2, 10), HEADSET.mic(15, 1, 15), { type: "choice", key: "mutelight", title: "Light of the muted microphone", value: "4", options: [["0", "Off"], ["1", "Low"], ["4", "Medium"], ["10", "High"]] }] },
        { title: "Game and chat", rows: [{ type: "value", key: "balance", title: "Balance", value: "Game 100% · Chat 100%", sub: "Turn the dial on the headset to change it" }] },
        { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "5", "10", "15", "30", "45", "60", "75", "90"])] },
        { title: "Equalizer in the headset", rows: HEADSET.bands("eq", [-5, -3.5, -1, -3.5, -2.5, 4, 6, -3.5, 0, 0], 10) },
        S.f && S.f.try === "open" ? { title: "Equalizer for Bluetooth", note: "Read when the headset is switched on, and after a change.", rows: HEADSET.bands("eqbt", [-6, -6, -6, 0, 0, 0, 0, 0, 0, 0], 10) }
          : { title: "Equalizer for Bluetooth", note: "Read when the headset is switched on. It is only shown on this headset, because one source alone says how it is changed.",
          rows: HEADSET.bands("eqbt", [0, 0, 0, 0, 0, 0, 0, 0, 0, 0], 10).map(r => ({ type: "value", title: r.title, value: r.value === null ? null : HEADSET.db(r.value) })) }] }) },
    { id: "hsnovacharging", name: "SteelSeries Arctis Nova 7 Gen 2", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(80, { charging: true }), page: HEADSET.nova },
    { id: "hsold", name: "SteelSeries Arctis Nova 7 or 7X", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(null, { word: "Normal" }),
      page: () => ({ readOnly: "This headset does not say what it is set to, so a change could not be checked. Change it in the maker's app.", groups: [
        { title: "Game and chat", rows: [{ type: "value", key: "balance", title: "Balance", value: "Game 100% · Chat 100%" }] }] }) },
    { id: "hsnova4", name: "SteelSeries Arctis Nova 4 or 4X", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(null, { word: "Normal" }),
      page: () => ({ readOnly: "This headset does not say what it is set to, so a change could not be checked. Change it in the maker's app.", groups: [
        { title: "Game and chat", rows: [{ type: "value", key: "balance", title: "Balance", value: "Game 100% · Chat 100%" }] }] }) },
    { id: "hslogi", name: "Logitech G733", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { word: "High" }),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.loud()] },
        { title: "Lights", note: HEADSET.once, rows: [{ type: "choice", key: "strips", title: "Strips", value: "7", options: HEADSET.LIGHT }, { type: "choice", key: "logo", title: "Logo", value: "1", options: HEADSET.LIGHT }] },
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
    { id: "hsvirtuoso", name: "Corsair Virtuoso RGB Wireless XT", model: "Headset with a USB dongle", brand: "Corsair", cls: "headphones", dongle: true, tone: "#d9b62c",
      parts: HEADSET.one(62), page: HEADSET.virtuoso },
    { id: "hscloud", name: "HyperX Cloud III S Wireless", model: "Headset with a USB dongle", brand: "HyperX", cls: "headphones", dongle: true, tone: "#d64545",
      parts: HEADSET.one(97),
      page: (d, f) => ({ groups: [
        { title: "Microphone", rows: [{ type: "choice", key: "side", title: "Hear your own voice", sub: "Also called sidetone or microphone monitoring", value: fv("kit.model") === "unsaid" ? "unsaid" : "1", options: [["0", "Off"], ["1", "On"]],
          words: v => ({ unsaid: "the headset says it only after a change", 0: "Off", 1: "On" })[v] }] },
        { title: "Power", rows: [HEADSET.timer("20", ["10", "20", "30"])] }] }) },
    { id: "hsalpha", name: "HyperX Cloud Alpha Wireless", model: "Headset with a USB dongle", brand: "HyperX", cls: "headphones", dongle: true, tone: "#d64545",
      parts: HEADSET.one(54),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.no("Hear your own voice", "What is known about changing it on this model is contradictory, so Device Center does not try.")] },
        { title: "Voice prompts", note: HEADSET.once, rows: [HEADSET.inzone.prompts()] },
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
        { title: "Voice prompts", rows: [HEADSET.inzone.prompts(), HEADSET.inzone.language()] },
        { title: "Power", rows: [HEADSET.timer("30", HEADSET.inzone.timer)] }] }) },
    { id: "hsinbuds", name: "Sony INZONE Buds", model: "Earbuds with a USB dongle", brand: "Sony", cls: "earbuds", dongle: true, tone: "#7a6ff0",
      parts: [{ key: "l", label: "Left", pct: 82 }, { key: "r", label: "Right", pct: 79 }, { key: "c", label: "Case", pct: 55 }],
      page: (d, f) => ({ note: `The level of the case is from when an earbud was last put in. ${HEADSET.untried}`, groups: [
        { title: "Noise control", rows: [HEADSET.inzone.noise(), HEADSET.inzone.level(f), HEADSET.inzone.voices(f)] },
        { title: "Microphone", rows: [HEADSET.own(3, 10)] },
        { title: "Game and chat", rows: [HEADSET.mix(50, 100, 10)] },
        { title: "Voice prompts", rows: [HEADSET.inzone.prompts(), HEADSET.inzone.language()] },
        { title: "Power", rows: [HEADSET.timer("15", ["0", "15"])] }] }) },
    { id: "hsh5", name: "Sony INZONE H5", model: "Headset with a USB dongle", brand: "Sony", cls: "headphones", dongle: true, tone: "#7a6ff0",
      parts: HEADSET.one(61, { charging: true }),
      page: () => ({ readOnly: "Device Center only reads the battery of this model.", groups: [{ title: "Settings", rows: [
        HEADSET.no("Hear your own voice", "How to change it on this model is not confirmed yet."),
        HEADSET.no("Turn off when not used", "How to change it on this model is not known.")] }] }) },
    { id: "hsv2hs", name: "Razer BlackShark V2 HyperSpeed", model: "Headset with a USB dongle", brand: "Razer", cls: "headphones", dongle: true, tone: "#44c553",
      parts: HEADSET.one(68, { charging: false }),
      page: () => ({ note: HEADSET.untried, groups: [
        { title: "Microphone", rows: [HEADSET.own(6, 10)] },
        { title: "Sound", rows: [{ type: "choice", key: "eq", title: "Equalizer", sub: "The sound presets kept in the headset", value: "7", options: [["0", "Flat"], ["7", "Game"], ["8", "Music"], ["9", "Movie"], ["255", "Custom"]] }] },
        { title: "Calls", rows: [{ type: "switch", key: "dnd", title: "Block Bluetooth calls", sub: "Calls on your phone do not interrupt the game", value: "off" }] },
        { title: "Light on the dongle", rows: [{ type: "choice", key: "light", title: "Shows", value: "1", options: [["0", "Nothing"], ["1", "Connection"], ["2", "Battery"], ["3", "Warnings"]] }] },
        { title: "Power", rows: [HEADSET.timer("15", ["0", "15", "30", "45", "60"])] }] }) },
    { id: "hsv3pro", name: "Razer BlackShark V3 Pro", model: "Headset with a USB dongle", brand: "Razer", cls: "headphones", dongle: true, tone: "#44c553",
      parts: HEADSET.one(70),
      page: (d, f) => ({ note: HEADSET.untried.replace("It is read once a minute.", "It is asked once when it is switched on, and then tells its battery by itself, because asking often breaks its radio link."), groups: [
        { title: "Noise control", rows: [{ ...HEADSET.inzone.noise(), value: "ambient" },
          { type: "slider", key: "noiselevel", title: "Noise control level", value: 3, min: 1, max: 4, words: v => `${v} of 4`, locked: f("noise") === "off" ? "Only while noise control is on" : "" }] },
        { title: "Microphone", rows: [HEADSET.own(4, 15)] },
        { title: "Game and chat", rows: [HEADSET.mix(10, 20, 1)] },
        { title: "Calls", rows: [{ type: "choice", key: "callsound", title: "Game sound during a call", sub: "What the game does while a call over Bluetooth is on", value: "1", options: [["0", "Mixed"], ["1", "Lower"], ["2", "Muted"]] }] },
        { title: "Buttons", rows: [{ type: "value", title: "Function key", value: "Sidetone", sub: "It is only shown on this headset, because nobody is known to have changed it on this model." }] },
        { title: "Power", rows: [HEADSET.timer("30", ["0", "15", "30", "45", "60"])] }] }) },
    { id: "hsv3x", name: "Razer BlackShark V3 X", model: "Headset with a USB dongle", brand: "Razer", cls: "headphones", dongle: true, tone: "#44c553",
      parts: HEADSET.one(92, { charging: false }),
      page: () => ({ note: HEADSET.untried, groups: [
        { title: "Microphone", rows: [HEADSET.own(5, 15), { type: "switch", key: "filter", title: "Noise filter", sub: "Keeps sounds around you out of your microphone", value: "on" }] },
        { title: "Power", rows: [HEADSET.timer("60", ["30", "45", "60"]), { type: "switch", key: "saving", title: "Power saving", value: "off" }] },
        { title: "Equalizer in the headset", note: HEADSET.once, rows: HEADSET.bands("eq", [1, -3, 0, 0, 0, 0, 0, 0, 0, 6], 6, "", ["31 Hz", "63 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"], 1) }] }) },
    { id: "hsbarx", name: "Razer Barracuda X (2022)", model: "Headset with a USB dongle", brand: "Razer", cls: "headphones", dongle: true, tone: "#44c553",
      parts: HEADSET.one(73, { charging: false }),
      page: () => ({ note: HEADSET.untried.replace("It is read once a minute.", "It is read every five minutes and when you open this page."), groups: [
        { title: "Microphone", rows: [HEADSET.no("Hear your own voice", "On a real one, changing it had no effect that could be heard.")] },
        { title: "Sound", rows: [{ type: "choice", key: "eq", title: "Equalizer", sub: "The sound presets kept in the headset", value: "7", options: [["0", "Default"], ["7", "Game"], ["8", "Music"], ["9", "Movie"], ["255", "Custom"]] }] },
        { title: "Calls", rows: [{ type: "switch", key: "dnd", title: "Block Bluetooth calls", sub: "Calls on your phone do not interrupt the game", value: "off" }] },
        { title: "Power", rows: [HEADSET.timer("15", ["0", "5", "15", "30", "45", "60"])] }] }) },
    { id: "hsv2ps", name: "Razer BlackShark V2 Pro for PlayStation", untold: true, model: "Headset with a USB dongle", brand: "Razer", cls: "headphones", dongle: true, tone: "#44c553",
      parts: HEADSET.one(null, { note: "not reported" }),
      page: () => ({ readOnly: "Device Center only reads the battery of this model. It tells its battery by itself, when it is switched on and when the level changes. Until then it is not known.", groups: [{ title: "Settings", rows: [
        HEADSET.no("Hear your own voice", "How to change it on this model is not known."),
        HEADSET.no("Turn off when not used", "How to change it on this model is not known.")] }] }) },
    { id: "hsa50", name: "Astro A50 (generation 4)", model: "Headset with a USB dongle", brand: "Astro", cls: "headphones", dongle: true, tone: "#d9b62c",
      parts: HEADSET.one(64, { charging: false }),
      page: () => ({ note: HEADSET.untried.replace("It is read once a minute.", "It is read once a minute. A change lasts until the base loses power. To keep it, save it in the maker's app."), groups: [
        { title: "Microphone", rows: [HEADSET.own(30, 100), { type: "slider", key: "miclevel", title: "Microphone level", value: 80, min: 0, max: 100, words: v => `${v} of 100` },
          { type: "choice", key: "gate", title: "Noise gate", sub: "How loud you must be before the microphone sends", value: "2", options: [["0", "Streaming"], ["1", "Night"], ["2", "Home"], ["3", "Tournament"]] }] },
        { title: "Game and chat", rows: [{ type: "value", title: "Balance", sub: "Turn the dial on the headset to change it", value: "Game 50% · Chat 50%" }] },
        { title: "Sound", rows: [{ type: "choice", key: "eq", title: "Equalizer", sub: "The sound presets kept in the headset", value: "1", options: [["1", "Preset 1"], ["2", "Preset 2"], ["3", "Preset 3"]] }] },
        { title: "What the stream port carries", rows: [{ type: "slider", key: "smic", title: "Microphone", value: 0, min: 0, max: 100, words: v => `${v} of 100` }, { type: "slider", key: "schat", title: "Chat", value: 70, min: 0, max: 100, words: v => `${v} of 100` }, { type: "slider", key: "sgame", title: "Game", value: 90, min: 0, max: 100, words: v => `${v} of 100` }, { type: "slider", key: "saux", title: "Aux", value: 0, min: 0, max: 100, words: v => `${v} of 100` }] },
        { title: "Power", rows: [HEADSET.no("Turn off when not used", "What is known about changing it on this model is contradictory, so Device Center does not try.")] }] }) },
    { id: "hsa505", name: "Astro A50 (generation 5)", baseonly: true, model: "Headset with a USB dongle", brand: "Astro", cls: "headphones", dongle: true, tone: "#d9b62c",
      parts: HEADSET.one(88, { charging: false }),
      page: () => ({ readOnly: "This headset does not say what it is set to, so a change could not be checked. Change it in the maker's app. The base does not say whether the headset is on: while it is off, these are its last values.", groups: [
        { title: "Game and chat", rows: [{ type: "value", title: "Balance", value: "Game 50% · Chat 50%" }] }] }) }
  ],
  scenes: {
    "headset": ["Arctis Nova 7 Gen 2", { dev: "hsnova" }],
    "headset-nova5": ["Nova 5: the equalizer for Bluetooth is only shown", { dev: "hsnova5" }],
    "headset-nova-pro": ["Nova Pro Wireless: own equalizer, line-out, screen", { dev: "hsnovapro" }],
    "headset-nova-pro-preset": ["Nova Pro Wireless: a preset, so the bands are locked", { dev: "hsnovapro", f: { preset: "1" } }],
    "headset-nova-omni": ["Nova Pro Omni: some settings can only be sent", { dev: "hselite" }],
    "headset-nova-elite": ["Nova Elite: two microphones", { dev: "hselitetwo" }],
    "headset-gamebuds": ["GameBuds: batteries, noise control and buttons", { dev: "hsgamebuds" }],
    "headset-gamebuds-wait": ["GameBuds: left single press waiting", { dev: "hsgamebuds", f: { leftsingle: "73>226" } }],
    "headset-gamebuds-failed": ["GameBuds: left single press not confirmed", { dev: "hsgamebuds", f: { buttons: "failed" } }],
    "headset-gamebuds-unknown": ["GameBuds: one action cannot be restored", { dev: "hsgamebuds", f: { buttons: "unknown" } }],
    "headset-gamebuds-missing": ["GameBuds: button table unavailable", { dev: "hsgamebuds", f: { buttons: "missing" } }],
    "headset-g933": ["G933: equalizer in the headset, lights", { dev: "hsg933" }],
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
    "headset-steps": ["Nova 7, first firmware: values can only be sent", { dev: "hsold" }],
    "headset-logitech": ["Logitech G733: battery in words", { dev: "hslogi" }],
    "headset-logitech-low": ["Logitech G733: battery low", { dev: "hslogilow" }],
    "headset-logitech-charging": ["Logitech G733: charging, no level", { dev: "hslogicharging" }],
    "headset-logitech-wait": ["Logitech G733: level waiting", { dev: "hslogi", f: { side: "30>60" } }],
    "headset-prox": ["PRO X Wireless: sidetone and timer", { dev: "hsprox" }],
    "headset-virtuoso": ["Virtuoso XT: sidetone level, timer and brightness", { dev: "hsvirtuoso" }],
    "headset-virtuoso-recovery": ["Virtuoso XT: restore normal operation", { dev: "hsvirtuoso", f: { "xt.recovery": "yes" } }],
    "headset-corsair": ["Corsair Void Elite: battery only", { dev: "hsvoid" }],
    "headset-hyperx": ["Cloud III S: on or off, no Never", { dev: "hscloud" }],
    "headset-alpha": ["Cloud Alpha Wireless: timer and voice prompts", { dev: "hsalpha" }],
    "headset-maxwell2": ["Maxwell 2: noise filter, no timer", { dev: "hsmaxwell" }],
    "headset-maxwell2-seems-off": ["Maxwell 2 on Linux, headset off", { dev: "hsmaxwell", f: { "kit.link": "off", "kit.dongle": "seemsoff" } }],
    "headset-inzone-h9": ["INZONE H9 II", { dev: "hsh9" }],
    "headset-inzone-h9-ambient": ["INZONE H9 II: ambient sound", { dev: "hsh9", f: { noise: "ambient" } }],
    "headset-inzone-h9-wait": ["INZONE H9 II: noise control waiting", { dev: "hsh9", f: { noise: "nc>ambient" } }],
    "headset-inzone-h9-failed": ["INZONE H9 II: balance not confirmed", { dev: "hsh9", f: { mix: "50!70" } }],
    "headset-inzone-buds": ["INZONE Buds: three batteries", { dev: "hsinbuds" }],
    "headset-inzone-h5": ["INZONE H5: battery only", { dev: "hsh5" }],
    "headset-razer": ["BlackShark V2 HyperSpeed", { dev: "hsv2hs" }],
    "headset-razer-v3": ["BlackShark V3 Pro: asked once", { dev: "hsv3pro" }],
    "headset-razer-v3x": ["BlackShark V3 X: power saving", { dev: "hsv3x" }],
    "headset-razer-remote": ["Barracuda X: read every five minutes", { dev: "hsbarx" }],
    "headset-razer-ps": ["BlackShark V2 Pro for PlayStation: battery not told yet", { dev: "hsv2ps" }],
    "headset-astro-a50": ["Astro A50, generation 4", { dev: "hsa50" }],
    "headset-astro-a50-gen5": ["Astro A50, generation 5: battery and balance", { dev: "hsa505" }],
    "headset-home-low": ["Home: headset battery low", { view: "home", dev: "hslogilow" }],
    "headset-home-failed": ["Home: change not confirmed", { view: "home", dev: "hsnova", f: { side: "1!3" } }],
    "headset-hyperx-unsaid": ["Cloud III S that does not answer for its sidetone", { dev: "hscloud", f: { "kit.model": "unsaid", side: "unsaid" } }]
  }
});
