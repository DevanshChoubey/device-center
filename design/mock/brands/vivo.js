/* vivo: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. What each model has: crates/dc-protocol/src/vivo/models.rs. The locks are dc-api's
   (crates/dc-api/src/vivo.rs), and the page is crates/dc-app/src/view/brands/vivo.rs. */
(() => {
  const MODES = [["off", "off", "Off"], ["transparency", "transparency", "Transparency"], ["nc", "nc", "Noise Cancelling"]];
  const MODE = { off: "Off", transparency: "Transparency", nc: "Noise cancelling" };
  const LEVELS = [["adaptive", "Adaptive"], ["mild", "Mild"], ["standard", "Standard"], ["deep", "Deep"], ["plane", "Plane"], ["metro", "Metro"], ["bus", "Bus"]];
  const EQ3 = [["standard", "Standard"], ["vocal", "Vocal"], ["bass", "Bass"]], EQ4 = [...EQ3, ["treble", "Treble"]], EQ5 = [...EQ4, ["audiobook", "Audiobook"]], EQ6 = [...EQ5, ["hifi", "Master Hi-Fi"]];
  const NEEDS_NC = "The level can be changed only while noise cancelling is on.";
  const NEEDS_T = "The kind of transparency can be changed only while transparency is on.";
  const NO_LEVEL = "The earbuds report a noise control level Device Center does not know, and a change would have to send it back.";
  const parts = (l, r, c) => [{ key: "l", label: "Left", pct: l }, { key: "r", label: "Right", pct: r }, { key: "c", label: "Case", pct: c }];
  const strip = o => ({ type: "modes", key: "nc", title: "Noise control", value: "nc", options: MODES, words: v => MODE[v], ...o });
  const eq = options => ({ type: "choice", key: "eq", title: "EQ preset", value: "standard", options });
  const wear = () => ({ title: "Controls", rows: [
    { type: "switch", key: "wear", title: "In-ear detection", value: "on" },
    { type: "value", key: "places", title: "Earbuds", value: "Both in the ear", words: v => v }] });
  const A = "vivo4", B = "vivoair", C = "vivo5", D = "vivolisted";
  KIT.brand({
    group: "vivo settings",
    devices: [
      { id: A, name: "Metro Buds", model: "vivo TWS 4", brand: "vivo", cls: "earbuds", tone: "#4fb0e8", parts: parts(80, 75, 60), about: { firmware: "1.4.2" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [
            strip(f("level") === "0x04" ? { locked: NO_LEVEL } : {}),
            { type: "choice", key: "level", title: "Noise cancelling level", value: "deep", options: LEVELS, locked: f("nc") === "nc" ? "" : NEEDS_NC, words: v => v === "0x04" ? "unrecognised value (0x04)" : LEVELS.find(o => o[0] === v)[1] },
            { type: "choice", key: "through", title: "Transparency lets in", value: "all", options: [["all", "Everything"], ["voices", "Voices"]], locked: f("nc") === "transparency" ? "" : NEEDS_T }] },
          { title: "Sound", rows: [eq(EQ5), { type: "switch", key: "game", title: "Game mode", sub: "Less audio delay, for games", value: "off" }] },
          wear()] }) },
      { id: B, name: "Loft Buds", model: "vivo TWS Air3 Pro", brand: "vivo", cls: "earbuds", tone: "#ff8a3d", parts: parts(83, 82, 95), about: {},
        /* Two more presets, game mode and in-ear detection: approved 2026-12-26 by the coordinator, under the owner's delegation. */
        page: () => ({ groups: [{ title: "Noise control", rows: [strip()] }, { title: "Sound", rows: [eq(EQ5), { type: "switch", key: "game", title: "Game mode", sub: "Less audio delay, for games", value: "off" }] }, wear()],
          note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: in-ear detection. They come from the maker's own app. A change counts only when the earbuds confirm it." }) },
      { id: C, name: "Studio Buds", model: "vivo TWS 5 Hi-Fi", brand: "vivo", cls: "earbuds", tone: "#7c5cff", parts: parts(57, 91, 40), about: { firmware: "2.0.7" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [
            strip(),
            { type: "choice", key: "level", title: "Noise cancelling level", value: "adaptive", options: LEVELS, locked: f("nc") === "nc" ? "" : NEEDS_NC },
            { type: "choice", key: "through", title: "Transparency lets in", value: "voices", options: [["all", "Everything"], ["voices", "Voices"]], locked: f("nc") === "transparency" ? "" : NEEDS_T }] },
          { title: "Sound", rows: [eq(EQ6), { type: "switch", key: "game", title: "Game mode", sub: "Less audio delay, for games", value: "off" }] },
          wear()] }) },
      /* A model of the maker's list: no levels, no kinds, and the note. Approved 2026-12-30 by the coordinator, under the owner's delegation. */
      { id: D, name: "Field Buds", model: "iQOO TWS 2", brand: "vivo", cls: "earbuds", tone: "#3fbf8f", parts: parts(64, 70, 30), about: {},
        page: () => ({ groups: [{ title: "Noise control", rows: [strip()] }, { title: "Sound", rows: [eq(EQ4), { type: "switch", key: "game", title: "Game mode", sub: "Less audio delay, for games", value: "off" }] }, wear()],
          note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: noise control, EQ preset, game mode, in-ear detection. They come from the maker's own app. A change counts only when the earbuds confirm it." }) }],
    scenes: {
      "vivo": ["Settings", { dev: A }],
      "vivo-off": ["Noise control off: levels locked", { dev: A, f: { nc: "off" } }],
      "vivo-transparency": ["Transparency on", { dev: A, f: { nc: "transparency" } }],
      "vivo-mode-wait": ["Mode waiting", { dev: A, f: { nc: "nc>off" } }],
      "vivo-mode-failed": ["Mode not confirmed", { dev: A, f: { nc: "nc!off" } }],
      "vivo-level-wait": ["Level waiting", { dev: A, f: { level: "deep>plane" } }],
      "vivo-level-failed": ["Level not confirmed", { dev: A, f: { level: "deep!plane" } }],
      "vivo-level-unrec": ["Level not recognised", { dev: A, f: { level: "0x04" } }],
      "vivo-eq-wait": ["EQ preset waiting", { dev: A, f: { eq: "standard>bass" } }],
      "vivo-eq-failed": ["EQ preset not confirmed", { dev: A, f: { eq: "standard!bass" } }],
      "vivo-eq-noanswer": ["EQ preset: no answer", { dev: A, f: { "eq.read": "noanswer" } }],
      "vivo-game-wait": ["Game mode waiting", { dev: A, f: { game: "off>on" } }],
      "vivo-wear-failed": ["In-ear detection not confirmed", { dev: A, f: { wear: "on!off" } }],
      "vivo-places": ["One earbud in the case", { dev: A, f: { places: "Left in the ear, right in the case" } }],
      "vivo-reading": ["Reading", { dev: A, f: { "kit.state": "reading" } }],
      "vivo-noanswer": ["No answer", { dev: A, f: { "kit.state": "noanswer" } }],
      "vivo-busy": ["Used by another app", { dev: A, f: { "kit.state": "busy" } }],
      "vivo-bad": ["Values not readable", { dev: A, f: { "kit.state": "bad" } }],
      "vivo-earlier": ["Values from earlier", { dev: A, f: { "kit.state": "earlier" } }],
      "vivo-lost": ["Link lost", { dev: A, f: { "kit.link": "stale" } }],
      "vivo-air": ["TWS Air3 Pro", { dev: B }],
      "vivo-hifi": ["TWS 5 Hi-Fi", { dev: C }],
      "vivo-listed": ["A model of the maker's list", { dev: D }]
    }
  });
})();
