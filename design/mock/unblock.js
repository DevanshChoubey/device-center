/* Settings opened on 2026-12-24, when second sources were found: how a mouse follows the table, and the light below the keys.
   Loaded before inputs.js, whose rows, groups and device pages it uses, so a new setting looks and behaves like the ones beside it.
   Values are made up. Notes: NOTES.md, "Settings that were opened". */
const UNB = (() => {
  const MOVE = "unbmouse", THREE = "unbmouse3", BELOW = "unbkeys";
  const base = { kind: "mouse", by: "receiver", tone: "#3a9fd0", dpi: { min: 50, max: 26000, step: 50, stages: 8 }, zones: {}, effects: [], speeds: 0 };
  const vals = { dpi: "1600", stages: "800,1600,3200@2", poll: "1000", sleep: "120", debounce: "4", lift: "low", straight: "off", map: "-" };
  const devices = {
    [MOVE]: { ...base, name: "AJAZZ AJ179 Pro", pct: 85, vals },
    /* Its sensor has three heights. */
    [THREE]: { ...base, name: "AJAZZ AJ159 Apex", pct: 84, dpi: { ...base.dpi, max: 42000 }, three: true, vals: { ...vals, lift: "medium" } },
    [BELOW]: { name: "Hobby Board", kind: "keyboard", by: "cable", tone: "#5b8def", noBattery: "The battery can't be read by cable.", layers: 4,
      zones: { keys: ["static", "ffffff", 0], below: ["static", "2f6bff", 0] }, effects: ["off", "static"], speeds: 0,
      vals: { "bri.keys": "80", "bri.below": "60", map: "-" } }
  };
  const HEIGHT = { low: "Low", medium: "Medium", high: "High" };
  /* Its own group, between the buttons and the wheel. */
  const movement = (x, kr, fgrp) => !x.vals.lift ? "" : fgrp("Movement", [
    ...kr({ type: "choice", key: "lift", title: "Lift-off distance", sub: "How high the mouse can be lifted before the pointer stops. Low suits a hard mat.", value: x.vals.lift,
      options: ["low", ...(x.three ? ["medium"] : []), "high"].map(h => [h, HEIGHT[h]]), words: h => HEIGHT[h] }),
    ...kr({ type: "switch", key: "straight", title: "Straight lines", sub: "Makes an almost straight movement straight. Good for drawing lines, less so for aiming.", value: x.vals.straight })
  ]);
  const scenes = sc => ({
    "Mice and keyboards: settings that were opened": {
      "unb-move": ["How a mouse follows the table", sc(MOVE)],
      "unb-move-wait": ["Lift-off distance waiting", sc(MOVE, { [MOVE + ".lift"]: "low>high" })],
      "unb-move-failed": ["Straight lines not confirmed", sc(MOVE, { [MOVE + ".straight"]: "off!on" })],
      "unb-move-three": ["Three heights", sc(THREE)],
      "unb-below": ["A light below the keys", sc(BELOW, { "in.untried": "1" })],
      "unb-below-failed": ["The light below did not confirm", sc(BELOW, { [BELOW + ".bri.below"]: "60!80", "in.untried": "1" })]
    }
  });
  return { devices, ids: Object.keys(devices), movement, scenes };
})();
