/* Xiaomi and Redmi: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. What each model has: crates/dc-protocol/src/xiaomi/models.rs. The reasons are dc-api's
   (crates/dc-api/src/xiaomi.rs `read_only_reason`), and the page is crates/dc-app/src/view/brands/xiaomi.rs. */
(() => {
  const TAPS = [["play", "Play or pause"], ["prev", "Previous track"], ["next", "Next track"], ["up", "Volume up"], ["down", "Volume down"], ["none", "Nothing"]];
  /* Touch and hold of the Redmi Buds 6 Play: "Nothing" and "Voice assistant" too (approved 2026-12-26 by the coordinator, under the owner's delegation). */
  const HOLD = [...TAPS, ["assistant", "Voice assistant"]];
  const EQ = [["standard", "Standard"], ["treble", "Treble"], ["bass", "Bass"], ["voice", "Voice"]];
  const EQ_PLAY = [...EQ, ["boost", "Boost volume"]], EQ_PRO = [...EQ, ["custom", "Custom"]];
  const EQ_WORDS = v => (EQ_PLAY.concat(EQ_PRO).find(o => o[0] === v) || [v, v])[1];
  const GESTURES = [["Single", "single tap"], ["Double", "double tap"], ["Triple", "triple tap"], ["Hold", "touch and hold"]];
  const VOICE = [["assistant", "Voice assistant"], ["noise", "Noise control"]];
  const START = { Single: "none", Double: "play", lTriple: "prev", rTriple: "next", lHold: "up", rHold: "down" };
  /* `none`: the gestures that offer "Nothing"; `hold: false`: touch and hold is only shown; `fixed`: every gesture is, and `note` says why once;
     `acts`: the actions of a gesture that differ from the taps', by gesture (approved 2026-12-26 by the coordinator, under the owner's delegation). */
  const ear = (side, key, { none = "Single Double Triple Hold", hold = true, fixed = false, note = "", acts = {} } = {}) => ({ title: `${side} earbud`, note, rows: GESTURES.map(([g, name]) => {
    const row = { key: key + g, title: `${side} ${name}`, value: acts[g] === VOICE ? "noise" : START[g] || START[key + g] };
    if (fixed) return { ...row, type: "value", words: v => TAPS.find(o => o[0] === v)[1] };
    return { ...row, type: "choice", options: acts[g] ? acts[g] : !none.includes(g) ? TAPS.slice(0, 5) : g === "Hold" ? HOLD : TAPS, readOnly: g === "Hold" && !hold ? WHY : "" };
  }) });
  const STRIP = [["off", "off", "Off"], ["transparency", "transparency", "Transparency"], ["nc", "nc", "Noise Cancelling"]];
  const NOISE = { off: "Off", nc: "Noise cancelling", transparency: "Transparency" };
  const noise = { title: "Noise control", rows: [{ type: "modes", key: "noise", title: "Noise control", value: "nc", options: STRIP, words: v => NOISE[v] || v }] };
  /* The level belongs to the mode in use, so only its row is drawn. That of noise cancelling can be changed (the owner, 2026-12-29: "Open noise strength"; drawing approved
     by the coordinator, under the owner's delegation); the type of transparency is a value. `steps`: how many levels, where they have no names. */
  const LEVELS = [["light", "Light"], ["balanced", "Balanced"], ["deep", "Deep"]];
  const STRENGTH = "The earbuds confirm this, but on one model the sound did not change. As far as we know nobody has tried it on yours.";
  const AUTO_ON = "The level can be changed only while automatic noise cancelling is off.";
  const strong = (f, steps, own) => {
    const mode = f("noise").replace(/[>!].*/, "") || "nc", locked = f("auto") === "on" ? AUTO_ON : "", row = { key: "level", title: "Noise cancelling level", sub: STRENGTH, locked };
    return { title: "Noise control", rows: [noise.rows[0],
      { type: "switch", key: "auto", title: "Automatic noise cancelling", sub: "The earbuds set the level by the noise around you", value: "off" },
      ...(mode === "nc" ? [steps ? { ...row, type: "slider", value: 12, min: 1, max: steps, words: v => `${v} of ${steps}` } : { ...row, type: "choice", value: "balanced", options: LEVELS }]
        : mode === "transparency" ? [{ type: "value", title: "Transparency type", value: own, sub: "Device Center can't change it yet." }] : [])] };
  };
  const calls = { title: "On calls", rows: [{ type: "switch", key: "answer", title: "Auto answer", sub: "The earbuds answer calls without a press. The caller can hear you at once.", value: "off" }] };
  const eq = (options, value) => ({ type: "choice", key: "eq", title: "EQ preset", value, options, words: EQ_WORDS });
  const latency = why => ({ type: "switch", key: "latency", title: "Low latency", sub: "Less audio delay, for games", value: "off", readOnly: why });
  const WHY = "Not confirmed on this model yet, so Device Center only shows it.";
  const READ_ONLY = "Device Center only shows the settings of this model. Change them in the Xiaomi Earbuds app.";
  const ONLY_SHOWN = "Device Center only shows the settings without a control on this model. Change them in the Xiaomi Earbuds app.";
  const parts = (l, r, c) => [{ key: "l", label: "Left", pct: l }, { key: "r", label: "Right", pct: r }, { key: "c", label: "Case", pct: c }];
  const P = "xiplay", R = "xipro", L = "xilite", V = "xifive", L6 = "xisix", V5 = "xired";
  const NOBODY = what => `Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: ${what}. They come from Xiaomi's own list for this model. A change counts only when the earbuds confirm it.`;
  const SIX = { acts: { Hold: VOICE } }, FIVE = { acts: { Double: TAPS.slice(0, 3), Triple: TAPS.slice(1, 5), Hold: VOICE } };
  KIT.brand({
    group: "Xiaomi and Redmi settings",
    devices: [
      { id: P, name: "Metro Buds", model: "Redmi Buds 6 Play", brand: "Xiaomi", cls: "earbuds", tone: "#ff8a3d", parts: parts(80, 75, 60), about: { firmware: "1.0.5.2" },
        page: () => ({ groups: [{ title: "Sound", rows: [eq(EQ_PLAY, "standard"), latency("")] }, ear("Left", "l"), ear("Right", "r")] }) },
      { id: R, name: "Loft Buds", model: "Redmi Buds 6 Pro", brand: "Xiaomi", cls: "earbuds", tone: "#4fb0e8", parts: parts(90, 85, 40), about: { firmware: "2.0.1.7" },
        page: (d, f) => ({ groups: [strong(f, 20, "Regular"), { title: "Sound", rows: [eq(EQ_PRO, "bass"), latency(WHY)] }, calls, ear("Left", "l", SIX), ear("Right", "r", SIX)],
          note: NOBODY("nothing on the double tap, touch and hold, automatic noise cancelling, auto answer, noise cancelling level") }) },
      { id: L, name: "Quay Buds", model: "Redmi Buds 3 Pro", brand: "Xiaomi", cls: "earbuds", tone: "#2fc9b4", parts: parts(65, 70, 55), about: { firmware: "1.1.0.4" },
        /* The footnote says it once; old values and a lost link have a footnote of their own, so the cards say it then. */
        page: d => { const once = isLiveish(d) && fv("kit.state") !== "earlier"; return { note: once ? ONLY_SHOWN : undefined, groups: [noise, ear("Left", "l", { fixed: true, note: once ? "" : WHY }), ear("Right", "r", { fixed: true, note: once ? "" : WHY })] }; } },
      { id: V, name: "Mill Buds", model: "Xiaomi Buds 5 Pro", brand: "Xiaomi", cls: "earbuds", tone: "#b67cff", parts: parts(95, 90, 35), about: { firmware: "1.0.2.9" },
        page: () => ({ readOnly: READ_ONLY, groups: [noise, { title: "Sound", rows: [eq(EQ_PRO, "standard")] }, ear("Left", "l", { fixed: true }), ear("Right", "r", { fixed: true })] }) },
      /* The Redmi Buds 6 Lite and 5 were the two above until their settings could be changed (approved 2026-12-26 by the coordinator, under the owner's delegation). */
      { id: L6, name: "Pond Buds", model: "Redmi Buds 6 Lite", brand: "Xiaomi", cls: "earbuds", tone: "#2fc9b4", parts: parts(65, 70, 55), about: { firmware: "1.1.0.4" },
        page: () => ({ groups: [noise, { title: "Sound", rows: [eq(EQ_PRO, "standard")] }, ear("Left", "l", SIX), ear("Right", "r", SIX)], note: NOBODY("taps, touch and hold") }) },
      { id: V5, name: "Brook Buds", model: "Redmi Buds 5", brand: "Xiaomi", cls: "earbuds", tone: "#b67cff", parts: parts(95, 90, 35), about: { firmware: "1.0.2.9" },
        page: (d, f) => ({ groups: [strong(f, 0, "Voices"), { title: "Sound", rows: [eq(EQ, "standard")] }, calls, ear("Left", "l", FIVE), ear("Right", "r", FIVE)],
          note: NOBODY("taps, touch and hold, automatic noise cancelling, auto answer, noise cancelling level") }) }],
    scenes: {
      "xiaomi": ["Settings", { dev: P }],
      "xiaomi-eq-wait": ["EQ preset waiting", { dev: P, f: { eq: "standard>bass" } }],
      "xiaomi-eq-failed": ["EQ preset not confirmed", { dev: P, f: { eq: "standard!bass" } }],
      "xiaomi-eq-refused": ["EQ preset refused", { dev: P, f: { "eq.refused": "the earbuds refused the change" } }],
      "xiaomi-eq-custom": ["EQ preset not in the list", { dev: P, f: { eq: "custom" } }],
      "xiaomi-latency-wait": ["Low latency waiting", { dev: P, f: { latency: "off>on" } }],
      "xiaomi-latency-failed": ["Low latency not confirmed", { dev: P, f: { latency: "off!on" } }],
      "xiaomi-gesture-wait": ["Gesture waiting", { dev: P, f: { lDouble: "play>next" } }],
      "xiaomi-gesture-failed": ["Gesture not confirmed", { dev: P, f: { lDouble: "play!next" } }],
      "xiaomi-gesture-unrec": ["Gesture not recognised", { dev: P, f: { "lTriple.unrec": "0x07" } }],
      "xiaomi-gesture-missing": ["Gesture not reported", { dev: P, f: { "lTriple.read": "notlisted", "rTriple.read": "notlisted" } }],
      "xiaomi-reading": ["Reading", { dev: P, f: { "kit.state": "reading" } }],
      "xiaomi-noanswer": ["No answer", { dev: P, f: { "kit.state": "noanswer" } }],
      "xiaomi-busy": ["Used by another app", { dev: P, f: { "kit.state": "busy" } }],
      "xiaomi-bad": ["Values not readable", { dev: P, f: { "kit.state": "bad" } }],
      "xiaomi-earlier": ["Values from earlier", { dev: P, f: { "kit.state": "earlier" } }],
      "xiaomi-lost": ["Link lost", { dev: P, f: { "kit.link": "stale" } }],
      "xiaomi-pro": ["Noise control, and what is only shown", { dev: R }],
      "xiaomi-noise-wait": ["Noise control waiting", { dev: R, f: { noise: "nc>transparency" } }],
      "xiaomi-noise-failed": ["Noise control not confirmed", { dev: R, f: { noise: "nc!transparency" } }],
      "xiaomi-noise-refused": ["Noise control refused", { dev: R, f: { "noise.refused": "the earbuds refused the change" } }],
      "xiaomi-noise-unrec": ["Noise control not recognised", { dev: R, f: { "noise.unrec": "0x03" } }],
      "xiaomi-lite": ["Gestures only shown", { dev: L }],
      "xiaomi-lite-lost": ["Gestures only shown: link lost", { dev: L, f: { "kit.link": "stale" } }],
      "xiaomi-read": ["Values only", { dev: V }],
      "xiaomi-read-noanswer": ["Values only: no answer", { dev: V, f: { "kit.state": "noanswer" } }],
      "xiaomi-6lite": ["Redmi Buds 6 Lite", { dev: L6 }],
      "xiaomi-5": ["Redmi Buds 5: three levels", { dev: V5 }],
      "xiaomi-5-transparency": ["Transparency type", { dev: V5, f: { noise: "transparency" } }],
      "xiaomi-5-off": ["Noise control off: no level", { dev: V5, f: { noise: "off" } }],
      "xiaomi-level-wait": ["Level waiting", { dev: V5, f: { level: "balanced>deep" } }],
      "xiaomi-level-failed": ["Level not confirmed", { dev: V5, f: { level: "balanced!deep" } }],
      "xiaomi-answer-wait": ["Auto answer waiting", { dev: V5, f: { answer: "off>on" } }],
      "xiaomi-auto-failed": ["Automatic noise cancelling not confirmed", { dev: V5, f: { auto: "off!on" } }],
      "xiaomi-auto": ["Automatic noise cancelling on", { dev: R, f: { auto: "on" } }],
      "xiaomi-read-lost": ["Values only: link lost", { dev: V, f: { "kit.link": "stale" } }]
    }
  });
})();
