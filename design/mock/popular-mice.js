/* What the popular Logitech and Razer mice have beyond the other mice (approved 2026-12-24 by the coordinator, under the owner's delegation).
   Loaded before inputs.js, which draws these devices with the same rows as any mouse and asks here for what is new: what a button can do to the
   mouse itself, its second layer, the shift DPI, the DPI it starts with, the lift-off distance, and two lights in a stored profile.
   Values are made up. No approved scene uses any of it. Notes: NOTES.md, "Popular mice". */
const POP = (() => {
  const HOLD = "Layer 2 while held", SHIFT = "Shift DPI while held";
  const OWN = ["DPI up", "DPI down", "Next DPI stage"], SCROLL = ["Scroll left", "Scroll right"];
  const LOGI = [...OWN, SHIFT, "Next profile", ...SCROLL, HOLD], RAZER = [...OWN, "400 DPI while held", "800 DPI while held", ...SCROLL, HOLD];
  const logi = { kind: "mouse", tone: "#5b8def", logi: true, layers: 2, own: LOGI, effects: ["off", "static", "breathing", "spectrum"], speeds: 0, profiles: [1, 2] };
  const devices = {
    popg502: { ...logi, name: "Logitech G502 HERO", by: "cable", dpi: { min: 100, max: 25600, step: 50, stages: 5 }, zones: { logo: ["static", "2f6bff", 0], dpi: ["breathing", "2f6bff", 0] },
      vals: { profile: "1", dpi: "1600", stages: "400,800,1600,3200@2", shift: "400", first: "1600", poll: "1000", onboard: "on", map: "shift=Layer 2 while held~2.rear=Volume down~2.front=Volume up" } },
    popx2: { ...logi, name: "Logitech PRO X SUPERLIGHT 2", by: "receiver", pct: 81, dpi: { min: 100, max: 32000, step: 50, stages: 5 }, zones: {}, lod: true, rates: ["125", "250", "500", "1000", "2000", "4000", "8000"],
      vals: { profile: "1", dpi: "1600", stages: "800,1600,3200@1", shift: "800", first: "1600", poll: "1000", lod: "medium", onboard: "on", map: "-" } },
    popviper: { name: "Razer Viper V4 Pro", kind: "mouse", by: "receiver", tone: "#4caf50", pct: 64, layers: 2, own: RAZER, dpi: { min: 100, max: 30000, step: 50, stages: 5 }, zones: {}, effects: [], speeds: 0,
      vals: { dpi: "1600", stages: "400,800,1600,3200,6400@2", poll: "1000", sleep: "300", turn: "-10", dynamic: "off", curve: "classic", lamp1: "battery", lamp2: "link", lamp3: "off", map: "rear=Layer 2 while held~2.mid=Mute" } }
  };
  /* The second layer, by its own numbers: "2." and the button. What each does when new is nothing. */
  const second = d => d.layers === 2 && d.kind === "mouse";
  const layerNote = (map, on) => { const has = Object.entries(map).some(([id, does]) => !id.startsWith("2.") && does === HOLD);
    return `<div class="status-line">Layer 2 is what the buttons do while a button with “${HOLD}” is held. ${has ? "" : on === 2 ? "No button does that yet: choose one in layer 1 first." : "No button does that yet."}</div>`; };
  /* Which stage is meant is chosen by its value. */
  const dpiRows = (d, x, kr, list) => !x.logi || !x.vals.shift ? [] : [
    ...kr({ type: "choice", key: "shift", title: "Shift DPI", sub: `The DPI while a button with “${SHIFT}” is held`, value: x.vals.shift, options: list.map(n => [n, n]), words: v => `stage ${list.indexOf(v) + 1}` }),
    ...kr({ type: "choice", key: "first", title: "DPI at the start", sub: "The stage the mouse begins with when it is switched on", value: x.vals.first, options: list.map(n => [n, n]), words: v => `stage ${list.indexOf(v) + 1}` })];
  const lodRows = (d, x, kr) => !x.lod ? [] : kr({ type: "choice", key: "lod", title: "Lift-off distance", sub: "How far above the pad the mouse still follows, for all its DPI stages", value: x.vals.lod, options: [["low", "Low"], ["medium", "Medium"], ["high", "High"]], words: v => v });
  const H = "popg502", X2 = "popx2", V = "popviper", mp = { sub: "in-map" };
  const scenes = sc => ({ "Mice and keyboards: popular mice": {
    "pop-hero": ["G502 HERO: shift DPI, start DPI, two lights", sc(H, { "in.untried": "1" })], "pop-hero-dpilight": ["The lights that show the DPI", sc(H, { "in.zone": "dpi" })],
    "pop-hero-shift-wait": ["Shift DPI waiting", sc(H, { [H + ".shift"]: "400>800" })], "pop-hero-shift-failed": ["Shift DPI not confirmed", sc(H, { [H + ".shift"]: "400!800" })],
    "pop-hero-buttons": ["What a button does to the mouse itself", sc(H, { "in.key": "shift" }, mp)], "pop-hero-layer2": ["Its second layer", sc(H, { "in.layer": "2", "in.key": "2.rear" }, mp)],
    "pop-hero-layer2-main": ["Second layer: a main button stays", sc(H, { "in.layer": "2", "in.key": "2.left" }, mp)], "pop-hero-reset": ["Put every original back, with lights and DPI", sc(H, { "in.beside": "1" }, { ...mp, dialog: "in-map" })],
    "pop-x2": ["PRO X SUPERLIGHT 2: lift-off distance", sc(X2, { "in.untried": "1" })], "pop-x2-layer2-none": ["Second layer, and no button for it", sc(X2, { "in.layer": "2", "in.key": "2.rear" }, mp)],
    "pop-viper-page": ["Viper V4 Pro: rotation, dynamic sensitivity, the lamps of the receiver", sc(V, { "in.untried": "1" })],
    "pop-viper": ["Viper V4 Pro: buttons", sc(V, { "in.key": "rear" }, mp)], "pop-viper-layer2": ["Viper V4 Pro: second layer", sc(V, { "in.layer": "2", "in.key": "2.mid" }, mp)],
    "pop-viper-wait": ["A button waiting", sc(V, { "in.key": "mid", [V + ".map"]: "rear=Layer 2 while held~2.mid=Mute>rear=Layer 2 while held~2.mid=Mute~mid=400 DPI while held" }, mp)] } });
  return { devices, second, layerNote, dpiRows, lodRows, scenes, HOLD, ids: Object.keys(devices) };
})();
