/* Galaxy Buds, the settings only Samsung's own apps show: the groups each Galaxy page gets under its approved ones. Drawn with the
   kit's rows; one demo device stands for one page. The format is described over pageKit in ../index.html. Names and values are
   fictional. What each model has is dc-protocol's (docs/galaxy-id-audit.md, "Settings of the newer models"). */
const GMORE = {
  buds: [{ key: "l", label: "Left", pct: 64 }, { key: "r", label: "Right", pct: 61 }, { key: "case", label: "Case", pct: 82 }],
  sw: (key, title, value, sub) => ({ type: "switch", key, title, sub, value }),
  bands: () => ["63 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"].map((title, i) => ({ type: "slider", key: `g${i}`, title,
    value: [4, 3, 1, 0, 0, 0, 1, 2, -3][i], min: -10, max: 10, words: v => v > 0 ? `+${v}` : `${v}` })),
  of: (id, name, groups) => ({ id, name, model: "Galaxy Buds3 Pro", brand: "Samsung", tone: "#4f8cff", parts: GMORE.buds, about: { firmware: "R630XXU0AZG2" }, page: () => ({ groups }) })
};
KIT.brand({
  group: "Galaxy: newer settings",
  devices: [
    GMORE.of("gmsound", "Sound page", [
      { title: "Your own curve", rows: GMORE.bands(), note: "The steps are those of Samsung's app, not decibels. The earbuds forget this curve when they turn off." },
      { title: "Voices and volume", rows: [GMORE.sw("vb", "Voice boost", "off", "Makes voices clearer"), GMORE.sw("vn", "Even volume", "on", "Brings quiet and loud parts closer together"),
        GMORE.sw("av", "Adaptive volume", "off", "The volume follows the noise around you"), GMORE.sw("fit", "Fit the sound to your ears", "off", "Adjusts the sound to how the earbuds sit")] },
      { title: "Calls", rows: [GMORE.sw("cc", "Clearer calls", "on", "The other person is easier to understand")] }]),
    GMORE.of("gmnoise", "Noise Control page", [{ title: "Around you", rows: [GMORE.sw("siren", "Listen for sirens", "on", "Ambient sound comes on when the earbuds hear a siren")] }]),
    GMORE.of("gmear", "Ear Detection page", [{ title: "On the earbuds", rows: [GMORE.sw("pause", "Pause by the earbuds", "on", "The earbuds pause the music themselves when you take one out"),
      GMORE.sw("calls", "Calls in the earbuds when worn", "on", "A call moves to the earbuds when you put them in")] }]),
    GMORE.of("gmambient", "Ambient Sound page", [{ title: "People near you", rows: [GMORE.sw("boost", "Conversation boost", "off", "Makes voices louder in the custom ambient sound")] }]),
    GMORE.of("gmcontrols", "Controls & Gestures page", [{ title: "Gestures", rows: [GMORE.sw("p1", "Single pinch", "on"), GMORE.sw("p2", "Double pinch", "on"), GMORE.sw("p3", "Triple pinch", "on"),
      GMORE.sw("ph", "Pinch and hold", "on"), GMORE.sw("c2", "Double pinch in calls", "on"), GMORE.sw("ch", "Pinch and hold in calls", "on"), GMORE.sw("swipe", "Swipe", "on", "Changes the volume")] }])
  ],
  scenes: {
    "galaxy-more-sound": ["Sound: own curve, voices, volume, calls", { dev: "gmsound" }],
    "galaxy-more-band-wait": ["A band waiting", { dev: "gmsound", f: { g0: "4>10" } }],
    "galaxy-more-siren": ["Noise Control: sirens", { dev: "gmnoise" }],
    "galaxy-more-ear": ["Ear Detection: what the earbuds do", { dev: "gmear" }],
    "galaxy-more-ambient": ["Ambient Sound: conversation boost", { dev: "gmambient" }],
    "galaxy-more-gestures": ["Controls: each gesture", { dev: "gmcontrols" }],
    "galaxy-more-gesture-failed": ["A gesture not confirmed", { dev: "gmcontrols", f: { p2: "on!off" } }]
  }
});
