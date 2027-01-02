/* Soundcore: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. Which model has and takes what is dc-api's answer (`SoundcoreOffer`); the reasons are its words.
   A reason that two rows of a group share is said once under the group; a reason about the whole model is the page's footnote. */
(() => {
  const ONE = "Not confirmed on this model yet, so Device Center only shows it.";
  const NONE = "Not confirmed on this model yet, so Device Center only shows it.";
  // Under a group where some rows are changed and the others only shown.
  const PARTLY = what => "Only the " + what + " can be changed here. The rest is not confirmed on this model yet, so Device Center only shows it.";
  const HEARING = "This device reports HearID data, and it is not known how to send that back, so this app does not change its equalizer: that could damage a hearing profile.";
  const ROCK = "Not offered: Rock. Not confirmed on this model yet, so Device Center does not set it.";
  const HOUR = "Not offered: Auto power off after 1 h. Not confirmed on this model yet, so Device Center does not set it.";
  const ALONE = "Take both earbuds out of the case to change a touch control.";
  const NOT_YET = "Not confirmed on this model yet, so Device Center only shows it.";
  const READ_ONLY = "Device Center only shows the settings of this model. Change them in the Soundcore app.";
  const APP = "Change it in the Soundcore app";
  const PRESETS = ["Soundcore Signature", "Acoustic", "Bass Booster", "Bass Reducer", "Classical", "Podcast", "Dance", "Deep", "Electronic", "Flat", "Hip-Hop", "Jazz", "Latin", "Lounge", "Piano", "Pop", "R&B", "Rock", "Small Speakers", "Spoken Word", "Treble Booster", "Treble Reducer"];
  const HZ = ["100 Hz", "200 Hz", "400 Hz", "800 Hz", "1.6 kHz", "3.2 kHz", "6.4 kHz", "12.8 kHz"];
  const ACT = ["Play or pause", "Previous track", "Next track", "Volume up", "Volume down", "Noise control", "Voice assistant"];
  const opts = l => l.map(x => [x, x]);
  const pick = (key, title, value, list, x = {}) => ({ type: "choice", key, title, value, options: opts(list), ...x });
  const sw = (key, title, value, x = {}) => ({ type: "switch", key, title, value, ...x });
  const val = (title, value, sub = "") => ({ type: "value", key: title.toLowerCase().replace(/[^a-z0-9]+/g, "-"), title, value, sub, words: v => v });
  const strip = value => ({ type: "modes", key: "mode", title: "Noise control", value, options: [["normal", "off", "Normal"], ["transparency", "transparency", "Transparency"], ["nc", "nc", "Noise Cancelling"]] });
  const db = v => `${v > 0 ? "+" : ""}${v} dB`;
  const eq = (value, rock) => pick("eq", "Equalizer", value, [...PRESETS.filter(p => rock || p !== "Rock"), "Custom"], { sub: value === "HearID (set in the Soundcore app)" ? "Choosing one turns HearID off" : "" });
  const curve = (gains) => ({ title: "Custom curve", rows: HZ.map((h, i) => ({ type: "slider", key: "b" + i, title: h, value: gains[i], min: -6, max: 6, words: db })), note: "A band is sent when you let go of it, with the other seven." });
  const both = (press, l, r, list, x) => ["left", "right"].map((side, i) => pick(`${press}-${side}`, `${press} press, ${side}`, [l, r][i], list, x));
  const CYCLE = ["Noise Cancelling, Transparency, Normal", "Noise Cancelling, Transparency", "Noise Cancelling, Normal", "Transparency, Normal"];
  const cycle = (value, x = {}) => pick("cycle", "Noise control cycle", value, CYCLE, { sub: "What a touch control set to Noise control steps through", ...x });
  const level = (value, n, sub) => pick("level", "Noise cancelling level", value, Array.from({ length: n }, (_, i) => String(i + 1)), { sub: "Used by the Manual type" });
  const buds = (l, r, c) => [{ key: "l", label: "Left", pct: l }, { key: "r", label: "Right", pct: r }, ...(c ? [{ key: "c", label: "Case", pct: c }] : [])];

  KIT.brand({
    group: "Soundcore settings",
    devices: [
      { id: "sc-l4nc", name: "Harbour Buds", model: "Soundcore Liberty 4 NC", brand: "Soundcore", cls: "earbuds", tone: "#6aa9ff", parts: buds(80, 60, 100), about: { firmware: "08.61" },
        page: (d, f) => { const e = f("eq") || "Pop"; return { groups: [
          { title: "Noise control", rows: [strip("nc"), pick("type", "Noise cancelling type", "Manual", ["Manual", "Adaptive", "Transportation"]), level("3", 5), val("Adaptive level", "2", "Set by the earbuds in the Adaptive type"),
            pick("transport", "Transport", "Plane", ["Plane", "Train", "Bus", "Car"], { sub: "Used by the Transportation type" }), pick("clear", "Transparency type", "Fully transparent", ["Fully transparent", "Vocal"]), sw("wind", "Wind noise reduction", "off"), sw("env", "Environment detection", "off")] },
          { title: "Equalizer", rows: [{ ...eq("Pop"), sub: e.startsWith("HearID") ? "Choosing one turns HearID off" : "" }], note: ROCK },
          e === "Custom" ? (fv("kit.model") === "tenths" ? { title: "Custom curve", rows: HZ.map((h, i) => val(h, ["+1.7 dB", "+1.8 dB", "+1.4 dB", "+0.6 dB", "-0.5 dB", "-0.9 dB", "-0.7 dB", "-0.1 dB"][i])), note: "This curve has gains between whole decibels, which this app cannot send. Choose a preset, then Custom, to make a new one." } : curve([4, 2, 0, -1, 0, 1, 3, 2])) : { title: "Custom curve", rows: [] },
          { title: "Touch controls", rows: [...both("Single", "Play or pause", "Play or pause", [...ACT, "Nothing"]), ...both("Double", "Previous track", "Next track", [...ACT, "Nothing"]), ...both("Long", "Noise control", "Noise control", [...ACT, "Nothing"]), ...both("Triple", "Voice assistant", "Nothing", [...ACT, "Nothing"]), cycle(CYCLE[0])] },
          { title: "Settings", rows: [sw("leak", "Sound leak compensation", "off"), sw("game", "Gaming mode", "off"), sw("tone", "Touch tone", "on"), sw("surround", "Surround sound", "off"), sw("wear", "Auto play and pause", "on"), sw("weartone", "Wearing tone", "on"), sw("lock", "Touch lock", "off", { readOnly: "Not confirmed on this model yet, so Device Center only shows it." }), sw("low", "Low battery prompt", "on"),
            pick("off", "Auto power off", "30 min", ["Off", "10 min", "20 min", "30 min", "1 h"]), val("Volume limit", "Off", "Hearing protection: change it in the Soundcore app")] },
          { title: "Connection", rows: [val("LDAC", "Off", APP), val("Dual connection", "On", APP), val("Connected devices", "Desk Laptop")] }] }; } },
      { id: "sc-a40", name: "Canal Buds", model: "Soundcore Space A40", brand: "Soundcore", cls: "earbuds", tone: "#8fd0a0", parts: buds(100, 80, 60), about: { firmware: "06.43" },
        page: () => { const m = fv("kit.model"), taps = [...ACT]; return { groups: [
          { title: "Noise control", rows: [strip("nc"), val("Noise cancelling type", "Manual"), val("Noise cancelling level", "3"), val("Adaptive level", "0", "Set by the earbuds in the Adaptive type"), val("Transparency type", "Fully transparent"), val("Wind noise reduction", "Off")], note: PARTLY("noise control mode") },
          { title: "Equalizer", rows: [m === "hearing" ? val("Equalizer", "Soundcore Signature", HEARING) : eq("Soundcore Signature")], note: m === "hearing" ? "" : ROCK },
          m === "alone" ? { title: "Touch controls", rows: [...both("Single", "Play or pause", "Play or pause", taps), ...both("Double", "Next track", "Next track", taps), ...both("Long", "Noise control", "Noise control", taps)].map(r => val(r.title, r.value)).concat(val("Noise control cycle", CYCLE[0], NONE)), note: ALONE }
          : { title: "Touch controls", rows: [...both("Single", "Volume down", "Volume up", taps.slice(0, 5)), ...both("Double", "Next track", "Play or pause", taps), ...both("Long", "Noise control", "Noise control", taps), val("Noise control cycle", CYCLE[0], NONE)],
            note: "Not offered: Noise control, Voice assistant, Gaming mode. Not confirmed on this model yet, so Device Center does not set it. Not offered: Nothing. This app cannot turn a touch control of this model on or off, only change what it does." },
          { title: "Settings", rows: [sw("tone", "Touch tone", "on"), sw("game", "Gaming mode", "off"), val("Auto power off", "30 min", NONE)] },
          { title: "Connection", rows: [val("LDAC", "Off", APP), val("Dual connection", "On", APP)] }] }; } },
      { id: "sc-p30i", name: "Pocket Tide", model: "Soundcore P30i / R50i NC", brand: "Soundcore", cls: "earbuds", tone: "#f0a35e", parts: buds(90, 90), about: { firmware: "01.65" },
        page: (d, f) => { const mode = f("mode") || "nc", nc = mode === "nc", type = f("type") || "Multi scene";
          const only = t => !nc ? `Turn on Noise Cancelling and choose the ${t} type to change this` : type !== t ? `Choose the ${t} type to change this` : "";
          return { groups: [
          { title: "Noise control", rows: [strip("nc"), pick("type", "Noise cancelling type", "Multi scene", ["Manual", "Adaptive", "Multi scene"], { locked: nc ? "" : "Turn on Noise Cancelling to change this" }), { ...level("4", 5), locked: only("Manual") }, val("Adaptive level", "1", "Set by the earbuds in the Adaptive type"), pick("transport", "Scene", "Outdoor", ["Public transport", "Outdoor", "Indoor"], { sub: "Used by the Multi scene type", locked: only("Multi scene") }), sw("wind", "Wind noise reduction", "off", { locked: mode === "normal" ? "Turn on Noise Cancelling or Transparency to change this" : "" })] },
          { title: "Equalizer", rows: [eq("Bass Booster")], note: ROCK },
          { title: "Touch controls", rows: [...both("Single", "Play or pause", "Play or pause", [...ACT, "Nothing"]), ...both("Double", "Previous track", "Next track", [...ACT, "Nothing"]), ...both("Triple", "Nothing", "Nothing", [...ACT, "Nothing"]), ...both("Long", "Noise control", "Noise control", [...ACT, "Nothing"]), cycle(CYCLE[1])] },
          { title: "Settings", rows: [sw("tone", "Touch tone", "on"), sw("surround", "Surround sound", "off"), sw("low", "Low battery prompt", "on"), sw("game", "Gaming mode", "off"), pick("off", "Auto power off", "20 min", ["Off", "10 min", "20 min", "30 min"])], note: HOUR },
          { title: "Connection", rows: [val("Dual connection", "On", APP)] }] }; } },
      { id: "sc-q20i", name: "Loft Headphones", model: "Soundcore Q20i", brand: "Soundcore", cls: "headphones", tone: "#b39ddb", parts: [{ key: "s", label: "Battery", pct: 60 }], about: { firmware: "05.08" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip("transparency"), val("Wind noise reduction", "On", ONE)], note: "This app cannot read this part of the noise control of this model yet." },
          { title: "Equalizer", rows: [eq("Soundcore Signature", true)] }] }) },
      { id: "sc-l4", name: "Quay Buds", model: "Soundcore Liberty 4", brand: "Soundcore", cls: "earbuds", tone: "#e58fb1", parts: [], about: { firmware: "03.23" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip("transparency"), sw("wind", "Wind noise reduction", "off")] },
          { title: "Equalizer", rows: [val("Equalizer", "Soundcore Signature")] },
          { title: "Touch controls", rows: [...both("Single", "Nothing", "Nothing", ACT), ...both("Double", "Play or pause", "Play or pause", ACT), ...both("Triple", "Previous track", "Next track", ACT), val("Noise control cycle", CYCLE[0])] },
          { title: "Settings", rows: [val("Auto play and pause", "On"), val("Wearing tone", "On"), { type: "value", title: "Low battery prompt", value: null, sub: "It is not known which firmware of this model has this setting." }, val("Auto power off", "Off")] },
          { title: "Connection", rows: [val("LDAC", "Off", APP), val("Dual connection", "On", APP)] }] }) },
      { id: "sc-l4pro", name: "Weir Buds", model: "Soundcore Liberty 4 Pro", brand: "Soundcore", cls: "earbuds", tone: "#a9b7d1", parts: buds(96, 98, 100), about: { firmware: "04.29" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [strip("nc"), sw("wind", "Wind noise reduction", "on")], note: "Changing the mode also changes how strong it is: noise cancelling and transparency go to their end of the scale. Set another strength in the Soundcore app." },
          { title: "Equalizer", rows: [val("Equalizer", "Custom", HEARING)] },
          { title: "Custom curve", rows: HZ.map((h, i) => val(h, db([2, 1, 0, 0, 0, 0, 0, 0][i]))) },
          { title: "Settings", rows: [sw("play", "Auto play and pause", "off"), pick("off", "Auto power off", "30 min", ["Off", "10 min", "20 min", "30 min", "1 h"])] },
          { title: "Connection", rows: [val("LDAC", "On", APP), val("Dual connection", "On", APP)] }] }) },
      /* The immersive experience is the P40i's one change, from the Soundcore app alone; everything else is only shown. */
      { id: "sc-p40i", name: "Slate Buds", model: "Soundcore P40i", brand: "Soundcore", cls: "earbuds", tone: "#7ec8c8", parts: buds(100, 100, 80), about: { firmware: "01.61" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [val("Noise control", "Noise Cancelling"), val("Noise cancelling type", "Multi scene"), val("Noise cancelling level", "5"), val("Adaptive level", "1", "Set by the earbuds in the Adaptive type"), val("Scene", "Outdoor"), val("Transparency type", "Vocal"), val("Wind noise reduction", "On")], note: NOT_YET },
          { title: "Equalizer", rows: [val("Equalizer", "Electronic", NOT_YET)] },
          { title: "Touch controls", rows: [...both("Single", "Nothing", "Nothing", []), ...both("Double", "Next track", "Play or pause", []), ...both("Triple", "Noise control", "Nothing", []), ...both("Long", "Noise control", "Noise control", [])].map(r => val(r.title, r.value)).concat([val("Noise control cycle", "Noise Cancelling, Normal")]), note: NOT_YET },
          { title: "Settings", rows: [val("Touch tone", "Off"), val("Low battery prompt", "—", "It is not known which firmware of this model has this setting."),
            { type: "choice", key: "immersive", title: "Immersive experience", value: "Off", options: [["Off"], ["Game mode"], ["Movie mode"]] },
            val("Auto power off", "30 min"), val("Volume limit", "95 dB", "Hearing protection: change it in the Soundcore app")], note: PARTLY("immersive experience") },
          { title: "Connection", rows: [val("Dual connection", "On", "Change it in the Soundcore app")] }],
          note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: immersive experience. A change counts only when the earbuds confirm it." }) },
      { id: "sc-aeroclip", name: "Clip Buds", model: "Soundcore AeroClip", brand: "Soundcore", cls: "earbuds", tone: "#7ec8c8", parts: buds(90, 90, 70), about: { firmware: "01.49" },
        page: () => ({ readOnly: READ_ONLY, groups: [
          { title: "Settings", rows: [val("Touch tone", "On")] }] }) },
      { id: "sc-check", name: "Soundcore Life Q30", model: "Model not known yet", brand: "", cls: "mic", tone: "#7d8293", parts: [], gs: "connecting", link: "unsupported", freshText: "Connecting…", freshShort: "Connecting…",
        page: () => ({ notice: "Device Center shows no controls until it knows the model.", groups: [] }) }
    ],
    scenes: {
      "soundcore": ["Liberty 4 NC", { dev: "sc-l4nc" }],
      "soundcore-custom": ["Custom curve", { dev: "sc-l4nc", f: { eq: "Custom" } }],
      "soundcore-tenths": ["Custom curve between whole decibels", { dev: "sc-l4nc", f: { eq: "Custom", "kit.model": "tenths" } }],
      "soundcore-hearid": ["HearID plays", { dev: "sc-l4nc", f: { eq: "HearID (set in the Soundcore app)" } }],
      "soundcore-wait": ["Mode waiting", { dev: "sc-l4nc", f: { mode: "nc>transparency" } }],
      "soundcore-failed": ["Mode not confirmed", { dev: "sc-l4nc", f: { mode: "nc!transparency" } }],
      "soundcore-band-wait": ["Band waiting", { dev: "sc-l4nc", f: { eq: "Custom", b0: "4>6" } }],
      "soundcore-eq-failed": ["Preset not confirmed", { dev: "sc-l4nc", f: { eq: "Pop!Jazz" } }],
      "soundcore-reading": ["First read", { dev: "sc-l4nc", f: { "kit.state": "reading" } }],
      "soundcore-noanswer": ["No answer", { dev: "sc-l4nc", f: { "kit.state": "noanswer" } }],
      "soundcore-earlier": ["Values from earlier", { dev: "sc-l4nc", f: { "kit.state": "earlier" } }],
      "soundcore-stale": ["Link lost", { dev: "sc-l4nc", f: { "kit.link": "stale" } }],
      "soundcore-a40": ["Space A40", { dev: "sc-a40" }],
      "soundcore-l4pro": ["Liberty 4 Pro", { dev: "sc-l4pro" }],
      "soundcore-hearing": ["Space A40 with a hearing test", { dev: "sc-a40", f: { "kit.model": "hearing" } }],
      "soundcore-alone": ["Space A40, one earbud in the case", { dev: "sc-a40", f: { "kit.model": "alone" } }],
      "soundcore-p30i": ["P30i / R50i NC", { dev: "sc-p30i" }],
      "soundcore-p30i-manual": ["P30i / R50i NC, Manual type", { dev: "sc-p30i", f: { type: "Manual" } }],
      "soundcore-p30i-transparency": ["P30i / R50i NC in Transparency", { dev: "sc-p30i", f: { mode: "transparency" } }],
      "soundcore-p30i-normal": ["P30i / R50i NC in Normal", { dev: "sc-p30i", f: { mode: "normal" } }],
      "soundcore-checking": ["Model not known yet", { dev: "sc-check" }],
      "soundcore-q20i": ["Q20i", { dev: "sc-q20i" }],
      "soundcore-modeonly": ["Liberty 4", { dev: "sc-l4" }],
      "soundcore-immersive": ["P40i: immersive experience", { dev: "sc-p40i" }],
      "soundcore-readonly": ["AeroClip: display only", { dev: "sc-aeroclip" }]
    }
  });
})();
