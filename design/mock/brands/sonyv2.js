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
  const dsee = { title: "Enhancements", rows: [{ type: "switch", key: "dsee", title: "DSEE", sub: "Upscales compressed music", value: "on" }] };
  /* One message holds the sensitivity and the duration, so an unknown one of the two keeps the other as it is. */
  const both = (a, b) => `Device Center sets both in one change, so ${a} cannot change until ${b} has a value Device Center knows.`;
  const chat = d => ({ title: "Speak-to-Chat", rows: [
    { type: "switch", key: "chat", title: "Speak-to-Chat", sub: "Pauses music and lets sound in when you talk", value: "off" },
    { type: "choice", key: "sens", title: "Sensitivity", value: "High", options: [["Auto"], ["High"], ["Low"]], locked: fv(`${d.id}.time.unrec`, "") && both("sensitivity", "duration") },
    { type: "choice", key: "time", title: "Duration", sub: "How long it waits after you stop talking", value: "Long", options: [["Short"], ["Standard"], ["Long"], ["Off"]], locked: fv(`${d.id}.sens.unrec`, "") && both("duration", "sensitivity") }] });
  const wearing = sub => ({ title: "Wearing", rows: [{ type: "switch", key: "pause", title: "Pause when you take them off", sub, value: "on" }] });
  const worn = sub => ({ title: "Battery", rows: [{ type: "switch", key: "power", title: "Auto power off", sub, value: "on" }] });
  const timer = { title: "Battery", rows: [{ type: "choice", key: "power", title: "Auto power off", value: "30 minutes",
    options: [["Off"], ["5 minutes"], ["30 minutes"], ["1 hour"], ["3 hours"]] }] };
  /* A value the model has and this app does not read or write: a dash with dc-api's reason. */
  const missing = (group, title, why) => ({ title: group, rows: [{ type: "value", title, value: null, sub: why }] });
  const voice = missing("Voice notifications", "Voice notifications", "voice notifications are turned off until they are verified on hardware: the sources for the command disagree");

  const PH = "The headphones pause the music themselves.", PE = "The earbuds pause the music themselves.";
  const OH = "Powers off when you take the headphones off. No timer.", OE = "Powers off when you take the earbuds out. No timer.";
  const over = pct => [{ key: "main", label: "Headphones", pct }], buds = [{ key: "l", label: "Left", pct: 70 }, { key: "r", label: "Right", pct: 72 }, { key: "case", label: "Case", pct: 90 }];

  KIT.brand({
    group: "Sony (protocol v2) settings",
    devices: [
      { id: "sv5", name: "Office Cans", model: "Sony WH-1000XM5", brand: "Sony", cls: "headphones", tone: "#6c7bff", parts: over(80), about: { firmware: "2.3.1" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "ambient", "off"], "ambient"), equalizer(), dsee, chat(d), wearing(PH), worn(OH), voice] }) },
      { id: "sv6", name: "Desk Cans", model: "Sony WH-1000XM6", brand: "Sony", cls: "headphones", tone: "#c9a35c", parts: over(64), about: { firmware: "1.4.0" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "ambient", "off"], "ambient", "noise control on models with adaptive ambient sound is not supported yet"),
          missing("Equalizer", "Equalizer", "the ten-band equalizer is not supported yet"), dsee, chat(d), wearing(PH), worn(OH), voice] }) },
      { id: "svw", name: "Rail Buds", model: "Sony WF-1000XM4", brand: "Sony", cls: "earbuds", tone: "#4fb0e8", parts: buds, about: { firmware: "2.0.1" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "wind", "ambient", "off"], "nc"), equalizer(), dsee, wearing(PE), worn(OE)] }) },
      { id: "svc", name: "Bus Buds", model: "Sony WF-C700N", brand: "Sony", cls: "earbuds", tone: "#93a0b8", parts: buds, about: { firmware: "1.0.8" },
        page: (d, f) => ({ groups: [listening(f, ["nc", "ambient", "off"], "nc"), equalizer(), dsee, timer] }) }],
    scenes: {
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
      "sonyv2-adaptive": ["Adaptive ambient and ten bands: read only", { dev: "sv6" }],
      "sonyv2-buds": ["Earbuds, with wind noise reduction", { dev: "svw" }],
      "sonyv2-timer": ["Auto power off by a timer", { dev: "svc" }],
      "sonyv2-timer-failed": ["Timer not confirmed", { dev: "svc", f: { power: "30 minutes!1 hour" } }]
    }
  });
}
