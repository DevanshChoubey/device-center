/* Sony (protocol v2): demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. */
{
  /* The words of the approved WH-1000XM4 pages (index.html modesBlock, pageSound, pageSub); see NOTES.md for what is new. */
  const LABEL = { nc: "Noise Cancelling", wind: "Wind Noise Reduction", ambient: "Ambient Sound", off: "Off" };
  /* Drawn in a strip of four: the approved short labels (modesBlock). */
  const SHORT = { wind: "Wind", ambient: "Ambient" };
  const FACE = { nc: "nc", wind: "wind", ambient: "transparency", off: "off" };
  const PRESETS = ["Off", "Bright", "Excited", "Mellow", "Custom"].map(p => [p, p]);
  const BANDS = [["b1", "400 Hz", 2], ["b2", "1 kHz", 3], ["b3", "2.5 kHz", 0], ["b4", "6.3 kHz", -1], ["b5", "16 kHz", 1], ["cb", "Clear Bass", 0]];
  const signed = v => +v > 0 ? `+${v}` : String(v);

  /* Before there is a value, the rows that depend on it (the level, the bands) are not known either. */
  const unread = () => ["reading", "noanswer", "busy", "bad"].includes(fv("kit.state", ""));
  /* The level and the voice switch are there in Ambient Sound only, as on the approved page. */
  const listening = (f, modes, value, readOnly) => ({ title: "Listening mode", rows: [
    { type: "modes", key: "mode", title: "Listening mode", value, options: modes.map(m => [m, FACE[m], LABEL[m], SHORT[m]]), readOnly },
    ...(!unread() && (f("mode") || value) === "ambient" ? readOnly
      ? [{ type: "value", key: "level", title: "Ambient level", value: 12 }, { type: "value", key: "voice", title: "Focus on voice", value: "On" }]
      : [{ type: "slider", key: "level", title: "Ambient level", value: 12, min: 1, max: 20 },
        { type: "switch", key: "voice", title: "Focus on voice", sub: "Lets voices through, keeps other noise down", value: "on" }] : [])] });
  const equalizer = () => ({ title: "Equalizer", rows: [{ type: "choice", key: "eq", title: unread() ? "Equalizer" : "Preset", value: "Bright", options: PRESETS },
    ...(unread() ? [] : BANDS).map(([key, title, value]) => ({ type: "slider", key, title, value, min: -10, max: 10, words: signed }))] });
  /* The WH-1000XM6 and WF-1000XM6: ten bands from -6 to 6. The bands are sliders where dc-api changes them, else one
     value with its reason. The presets are chips on these two and only shown on the WH-1000XM4C (approved 2026-12-26 by the coordinator, under the owner's delegation). */
  const TEN = [["t1", "31 Hz", 4], ["t2", "63 Hz", 3], ["t3", "125 Hz", 1], ["t4", "250 Hz", 0], ["t5", "500 Hz", 0], ["t6", "1 kHz", -1], ["t7", "2 kHz", 0], ["t8", "4 kHz", 2], ["t9", "8 kHz", 3], ["t10", "16 kHz", 1]];
  const PRESET_WHY = "Choosing a preset of this model's ten-band equalizer is not supported yet.";
  const TEN_PRESETS = ["Off", "Heavy", "Clear", "Hard", "Soft"].map(p => [p, p]);
  const tenBands = (why, presets = !why) => ({ title: "Equalizer", note: why || unread() ? "" : "A change to a band selects the Custom preset.", rows: unread() ? [{ type: "value", key: "eq", title: "Equalizer", value: "Custom" }] : [
    presets ? { type: "choice", key: "eq", title: "Preset", value: "Custom", options: TEN_PRESETS } : { type: "value", key: "eq", title: "Preset", value: "Custom", sub: PRESET_WHY },
    ...(why ? [{ type: "value", key: "bands", title: "Bands", value: TEN.map(b => signed(b[2])).join(", "), sub: why }]
      : TEN.map(([key, title, value]) => ({ type: "slider", key, title, value, min: -6, max: 6, words: signed })))] });
  /* A model that is only read: the footnote says why once, so no row does. */
  const ONLY_READ = "Device Center only shows the settings of this model. Change them in the Sony Sound Connect app.";
  const tenValues = () => ({ title: "Equalizer", rows: unread() ? [{ type: "value", key: "eq", title: "Equalizer", value: "Custom" }] : [
    { type: "value", key: "eq", title: "Preset", value: "Custom" }, { type: "value", key: "bands", title: "Bands", value: TEN.map(b => signed(b[2])).join(", ") }] });
  const dsee = { title: "Enhancements", rows: [{ type: "switch", key: "dsee", title: "DSEE", sub: "Upscales compressed music", value: "on" }] };
  /* One message holds the sensitivity and the duration, so an unknown one of the two keeps the other as it is. */
  const both = (a, b) => `Device Center sets both in one change, so ${a} cannot change until ${b} has a value Device Center knows.`;
  const chat = d => ({ title: "Speak-to-Chat", rows: [
    { type: "switch", key: "chat", title: "Speak-to-Chat", sub: "Pauses music and lets sound in when you talk", value: "off" },
    { type: "choice", key: "sens", title: "Sensitivity", value: "High", options: [["Auto"], ["High"], ["Low"]], locked: fv(`${d.id}.time.unrec`, "") && both("sensitivity", "duration") },
    { type: "choice", key: "time", title: "Duration", sub: "How long it waits after you stop talking", value: "Long", options: [["Short"], ["Standard"], ["Long"], ["Off"]], locked: fv(`${d.id}.sens.unrec`, "") && both("duration", "sensitivity") }] });
  const wearing = sub => ({ title: "Wearing", rows: [{ type: "switch", key: "pause", title: "Pause when you take them off", sub, value: "on" }] });
  const worn = sub => ({ title: "Battery", rows: [{ type: "switch", key: "power", title: "Auto power off", sub, value: "on" }] });
  /* A timer (WF-C700N, WH-CH720N) is only read: one project alone has the command that sets it. */
  const timer = { title: "Battery", rows: [{ type: "value", key: "power", title: "Auto power off", value: "15 minutes", sub: "Not confirmed on this model yet, so Device Center only shows it." }] };
  /* A value the model has and this app does not read or write: a dash with dc-api's reason. */
  const missing = (group, title, why) => ({ title: group, rows: [{ type: "value", title, value: null, sub: why }] });
  const voice = missing("Voice notifications", "Voice notifications", "not confirmed on this model yet, so Device Center does not show it");

  /* What the device lists itself (approved wording of the rows; the row kinds are the kit's). Which rows are there is its own list's. */
  const on = (key, title, value, sub) => ({ type: "switch", key, title, sub, value });
  const MUSIC = { title: "Music", rows: [{ type: "value", key: "codec", title: "Codec", value: "LDAC" },
    on("avol", "Adaptive volume", "off", "The volume follows the noise around you, so it can get louder by itself.")] };
  const WAYS = { title: "Ways of listening", note: "Only one of them can be on. The equalizer and DSEE can be off while one is.", rows: [
    on("bgm", "Background music", "on", "The music sounds as if it came from the room."),
    { type: "choice", key: "room", title: "Room", value: "Medium", options: [["Small"], ["Medium"], ["Large"]] },
    on("cinema", "Cinema", "off"), on("vboost", "Voice boost", "off", "Voices stand out."), on("leak", "Less sound for others", "off", "People near you hear less of it.")] };
  const TOUCHES = { title: "Touch and gestures", rows: [on("tpanel", "Touch controls", "on", "When this is off, touching does nothing."),
    { type: "choice", key: "taps", title: "Tap sensitivity", value: "Low", options: [["Low"], ["High"]] },
    on("nod", "Head gestures", "off", "Nod to answer a call, shake your head to refuse it."), on("vib", "Vibration", "on")] };
  const CALLS = { title: "Calls", rows: [on("sidetone", "Hear your own voice in calls", "off")] };
  const care = g => ({ ...g, rows: [...g.rows, on("care", "Battery care", "off", "Stops charging before the battery is full."), on("save", "Power saving", "off")] });
  const UNTRIED = "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: tap sensitivity, head gestures. A change counts only when the earbuds confirm it.";

  const PH = "The headphones pause the music themselves.", PE = "The earbuds pause the music themselves.";
  const OH = "Powers off when you take the headphones off. No timer.", OE = "Powers off when you take the earbuds out. No timer.";
  const over = pct => [{ key: "main", label: "Headphones", pct }], buds = [{ key: "l", label: "Left", pct: 70 }, { key: "r", label: "Right", pct: 72 }, { key: "case", label: "Case", pct: 90 }];

  KIT.brand({
    group: "Sony (protocol v2) settings",
    devices: [
      { id: "sv5", name: "Office Cans", model: "Sony WH-1000XM5", brand: "Sony", cls: "headphones", tone: "#6c7bff", parts: over(80), about: { firmware: "2.3.1" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "ambient", "off"], "ambient"), equalizer(), dsee, chat(d), wearing(PH), worn(OH), voice] }) },
      { id: "svo", name: "Tour Buds", model: "Sony WF-1000XM5", brand: "Sony", cls: "earbuds", tone: "#8a9a5b", parts: buds, about: { firmware: "6.1.0" },
        page: (d, f) => ({ note: UNTRIED, groups: [listening(f, ["nc", "ambient", "off"], "nc"), dsee, MUSIC, WAYS, wearing(PE), TOUCHES, CALLS, care(worn(OE))] }) },
      { id: "sv6", name: "Desk Cans", model: "Sony WH-1000XM6", brand: "Sony", cls: "headphones", tone: "#c9a35c", parts: over(64), about: { firmware: "1.4.0" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "ambient", "off"], "ambient"), tenBands(), dsee, chat(d), wearing(PH), worn(OH), voice] }) },
      { id: "svb", name: "Coast Buds", model: "Sony WF-1000XM6", brand: "Sony", cls: "earbuds", tone: "#6fae8d", parts: buds, about: { firmware: "1.2.0" },
        /* `kit.model: "shown"`: the mode and the bands only shown, as they were here until 2026-12-26; the app still has the state. */
        page: (d, f, why = fv("kit.model") === "shown" ? "Not confirmed on this model yet, so Device Center only shows it." : undefined) => ({ groups: [
          listening(f, ["nc", "ambient", "off"], "ambient", why), tenBands(why), dsee, chat(d), wearing(PE), worn(OE), voice] }) },
      { id: "svw", name: "Rail Buds", model: "Sony WF-1000XM4", brand: "Sony", cls: "earbuds", tone: "#4fb0e8", parts: buds, about: { firmware: "2.0.1" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "wind", "ambient", "off"], "nc"), equalizer(), dsee, wearing(PE), worn(OE)] }) },
      { id: "svc", name: "Bus Buds", model: "Sony WF-C700N", brand: "Sony", cls: "earbuds", tone: "#93a0b8", parts: buds, about: { firmware: "1.0.8" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "ambient", "off"], "nc"), equalizer(), dsee, timer] }) },
      { id: "sv4", name: "Loft Cans", model: "Sony WH-1000XM4C", brand: "Sony", cls: "headphones", tone: "#7fa3a0", parts: over(64), about: { firmware: "1.2.3" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "ambient", "off"], "ambient"), tenBands("", false), dsee,
          { title: "Wearing", rows: [{ type: "value", key: "pause", title: "Pause when you take them off", value: "On", sub: "Not confirmed on this model yet, so Device Center only shows it." }] }, worn(OH), voice] }) },
      { id: "svl", name: "Clip Buds", model: "Sony LinkBuds Clip", brand: "Sony", cls: "earbuds", tone: "#c98fb0", parts: buds, about: { firmware: "2.0.3" },
        /* `kit.model: "shown"`: only read, as this model was until 2026-12-28; the app still has the state. */
        page: () => fv("kit.model") === "shown" ? ({ readOnly: ONLY_READ, groups: [tenValues(), dsee, voice] }) : ({ groups: [tenBands(), dsee, voice] }) }],
    scenes: {
      "sonyv2-own": ["What the device lists itself", { dev: "svo" }],
      "sonyv2-own-wait": ["One of them waiting", { dev: "svo", f: { nod: "off>on" } }],
      "sonyv2-own-refused": ["Not available now, or another one is on", { dev: "svo", f: { "cinema.refused": "Only one way of listening can be on. Turn the other one off first." } }],
      "sonyv2": ["Headphones, all read", { dev: "sv5" }],
      "sonyv2-mode-wait": ["Mode waiting", { dev: "sv5", f: { mode: "ambient>nc" } }],
      "sonyv2-mode-failed": ["Mode not confirmed", { dev: "sv5", f: { mode: "ambient!nc" } }],
      "sonyv2-level-wait": ["Ambient level waiting", { dev: "sv5", f: { level: "12>15" } }],
      "sonyv2-eq-wait": ["Preset waiting", { dev: "sv5", f: { eq: "Bright>Mellow" } }],
      "sonyv2-band-failed": ["Band not confirmed", { dev: "sv5", f: { b2: "3!5" } }],
      "sonyv2-chat-wait": ["Speak-to-Chat waiting", { dev: "sv5", f: { chat: "off>on" } }],
      "sonyv2-chat-unknown": ["Sensitivity unrecognised", { dev: "sv5", f: { "sens.unrec": "0x05" } }],
      "sonyv2-earlier": ["Values from an earlier link", { dev: "sv5", f: { "kit.state": "earlier" } }],
      "sonyv2-reading": ["Reading", { dev: "sv5", f: { "kit.state": "reading" } }],
      "sonyv2-noanswer": ["No answer", { dev: "sv5", f: { "kit.state": "noanswer" } }],
      "sonyv2-busy": ["Control channel in use", { dev: "sv5", f: { "kit.state": "busy" } }],
      "sonyv2-lost": ["Link lost", { dev: "sv5", f: { "kit.link": "stale" } }],
      "sonyv2-off": ["Not connected", { dev: "sv5", f: { "kit.link": "off" } }],
      "sonyv2-xm6": ["Ten bands and adaptive ambient, both changed", { dev: "sv6" }],
      "sonyv2-xm6-mode-wait": ["Adaptive ambient: mode waiting", { dev: "sv6", f: { mode: "ambient>nc" } }],
      "sonyv2-xm6-band-wait": ["One of ten bands waiting", { dev: "sv6", f: { t6: "-1>6" } }],
      "sonyv2-xm6-band-failed": ["One of ten bands not confirmed", { dev: "sv6", f: { t6: "-1!6" } }],
      "sonyv2-xm6-noanswer": ["Ten bands: no answer", { dev: "sv6", f: { "kit.state": "noanswer" } }],
      "sonyv2-xm6-earbuds": ["Ten bands and adaptive ambient, earbuds", { dev: "svb" }],
      "sonyv2-xm6-buds": ["Ten bands and adaptive ambient: read only (no model is left)", { dev: "svb", f: { "kit.model": "shown" } }],
      "sonyv2-xm4c": ["WH-1000XM4C: the preset and the pause only shown", { dev: "sv4" }],
      "sonyv2-readonly": ["Only read: values and one footnote (no model is left)", { dev: "svl", f: { "kit.model": "shown" } }],
      "sonyv2-readonly-noanswer": ["Only read: no answer", { dev: "svl", f: { "kit.model": "shown", "kit.state": "noanswer" } }],
      "sonyv2-readonly-buds": ["Only read, earbuds", { dev: "svl", f: { "kit.model": "shown" } }],
      "sonyv2-clip": ["LinkBuds Clip: ten bands and presets", { dev: "svl" }],
      "sonyv2-buds": ["Earbuds, with wind noise reduction", { dev: "svw" }],
      "sonyv2-timer": ["Auto power off by a timer: read only", { dev: "svc" }]
    }
  });
}
