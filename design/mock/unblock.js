/* Settings opened on 2026-12-24, when second sources were found: how a mouse follows the table, the light below the keys,
   and rapid trigger of a magnetic key.
   Loaded before inputs.js, whose rows, groups and device pages it uses, so a new setting looks and behaves like the ones beside it.
   Values are made up. Notes: NOTES.md, "Settings that were opened". */
const UNB = (() => {
  const MOVE = "unbmouse", SYNC = "unbsync", CASE = "unbcase", THREE = "unbmouse3", BELOW = "unbkeys", STAGE = "unbwheel", LIT = "unblit", TURN = "unbturn";
  const base = { kind: "mouse", by: "receiver", tone: "#3a9fd0", dpi: { min: 50, max: 26000, step: 50, stages: 8 }, zones: {}, effects: [], speeds: 0 };
  const vals = { dpi: "1600", stages: "800,1600,3200@2", poll: "1000", sleep: "120", debounce: "4", lift: "low", straight: "off", map: "-" };
  /* The words are those of `access.rs` (`MAY_SEND_KEYS_TOO`, `THROUGH_HELPER_IN_CASE`). */
  const MISSING = "<b>Device Center needs its helper program to ask this mouse, and the program is not installed or was not allowed to start.</b> The .deb package of Device Center installs it, and so do the packages made from that; the Flatpak, the plain archive and a build of your own do not. It is needed because no source shows whether the keys that the buttons of this mouse press come together with its settings. Should they, they never reach Device Center.";
  const THROUGH = "No source shows whether the keys that the buttons of this mouse press come together with its settings, so a small helper program asks it. Should they, they never reach Device Center.";
  const devices = {
    [MOVE]: { ...base, name: "AJAZZ AJ179 Pro", pct: 85, vals },
    /* Its sensor has three heights. */
    [THREE]: { ...base, name: "AJAZZ AJ159 Apex", pct: 84, dpi: { ...base.dpi, max: 42000 }, three: true, vals: { ...vals, lift: "medium" } },
    /* Three ways for its sensor to work, and an angle. */
    [TURN]: { ...base, name: "MCHOSE A7 V2 Ultra+", pct: 77, dpi: { min: 200, max: 42000, step: 1, stages: 6 }, vals: { ...vals, sync: "on", ripple: "off", mode: "performance", turn: "0" } },
    /* Two more switches of its sensor. */
    [SYNC]: { ...base, name: "MCHOSE L7 Pro", pct: 80, dpi: { min: 200, max: 26000, step: 1, stages: 6 }, vals: { ...vals, sync: "on", ripple: "off" } },
    /* Linux: whether its settings come with the keys that its buttons press is not known, so the helper program asks it. */
    [CASE]: { ...base, name: "MCHOSE A7 V3 Pro", pct: 83, noNow: true, helper: true, words: { missing: MISSING, through: THROUGH }, dpi: { min: 200, max: 42000, step: 50, stages: 6 }, vals: { ...vals, sync: "on", ripple: "off" } },
    /* Its wheel has numbered stages: what each is, only the maker's app says. */
    [STAGE]: { ...base, name: "Razer Naga V2 Pro", pct: 71, tone: "#44d62c", dpi: { min: 100, max: 30000, step: 1, stages: 5 }, vals: { dpi: "1600", stages: "800,1600,3200@1", poll: "1000", stage: "2", map: "-" } },
    /* An office keyboard with a sensor for the light of the room: a row in place of the parts and effects of the others. */
    [LIT]: { name: "Logitech MX Keys S", kind: "keyboard", by: "receiver", tone: "#3a9fd0", pct: 75, office: true, zones: {}, effects: [], speeds: 0, vals: { fn: "off", keylight: "automatic" } },
    [BELOW]: { name: "Hobby Board", kind: "keyboard", by: "cable", tone: "#5b8def", noBattery: "The battery can't be read by cable.", layers: 4,
      zones: { keys: ["static", "ffffff", 0], below: ["static", "2f6bff", 0] }, effects: ["off", "static"], speeds: 0,
      vals: { "bri.keys": "80", "bri.below": "60", map: "-" } }
  };
  const MODES = [["performance", "Performance"], ["esports", "eSports"], ["ultra", "Ultra"]], degrees = v => +v ? `${v} ${Math.abs(v) === 1 ? "degree" : "degrees"}` : "Not turned";
  const HEIGHT = { low: "Low", medium: "Medium", high: "High" };
  /* Its own group, between the buttons and the wheel. */
  /* Turned sensor and dynamic sensitivity of a few Razer mice, 2026-12-28. */
  const turned = (x, kr, fgrp) => !x.vals.turn ? "" : fgrp("Movement", [
    ...kr({ type: "slider", key: "turn", title: "Rotation of the sensor", sub: "Turns the way the pointer goes, for a hand that holds the mouse at an angle", value: x.vals.turn, min: -44, max: 44, words: v => +v ? `${v} ${Math.abs(v) === 1 ? "degree" : "degrees"}` : "Not turned" }),
    ...kr({ type: "switch", key: "dynamic", title: "Dynamic sensitivity", sub: "The pointer goes further when you move the mouse faster", value: x.vals.dynamic }),
    ...kr({ type: "choice", key: "curve", title: "Curve of dynamic sensitivity", sub: "Counts only while dynamic sensitivity is on", value: x.vals.curve, options: [["classic", "Classic"], ["natural", "Natural"], ["jump", "Jump"]] })]);
  const lamps = (x, kr) => !x.vals.lamp1 ? [] : ["Left", "Middle", "Right"].flatMap((side, i) => kr({ type: "choice", key: `lamp${i + 1}`, title: `${side} lamp of the receiver`, sub: i ? "" : "What the small light on the receiver tells you", value: x.vals[`lamp${i + 1}`],
    options: [["off", "Off"], ["battery", "Battery"], ["link", "Connection"], ["rate", "Polling rate"], ["stage", "DPI stage"]] }));
  const movement = (x, kr, fgrp) => x.vals.turn ? turned(x, kr, fgrp) : !x.vals.lift ? "" : fgrp("Movement", [
    ...x.heights ? ATK.heightRow(x, kr, "Lift-off distance", "How high the mouse can be lifted before the pointer stops. Low suits a hard mat.") : kr({ type: "choice", key: "lift", title: "Lift-off distance", sub: "How high the mouse can be lifted before the pointer stops. Low suits a hard mat.", value: x.vals.lift,
      options: ["low", ...(x.three ? ["medium"] : []), "high"].map(h => [h, (x.mm || HEIGHT)[h]]), words: h => (x.mm || HEIGHT)[h] }),
    ...kr({ type: "switch", key: "straight", title: "Straight lines", sub: "Makes an almost straight movement straight. Good for drawing lines, less so for aiming.", value: x.vals.straight }),
    ...(x.vals.sync ? kr({ type: "switch", key: "sync", title: "Motion sync", sub: "Reads the sensor in step with the reports to the computer, so the pointer moves more evenly.", value: x.vals.sync }) : []),
    ...(x.vals.ripple ? kr({ type: "switch", key: "ripple", title: "Ripple control", sub: "Smooths small trembling of the pointer at a high DPI. The pointer can follow a little later.", value: x.vals.ripple }) : []),
    ...(x.vals.turn ? kr({ type: "slider", key: "turn", title: "Rotation of the sensor", sub: "Turns the way the pointer goes, for a hand that holds the mouse at an angle. No source says to which side + turns, so try a small angle first.", value: x.vals.turn, min: -30, max: 30, words: degrees }) : []),
    ...(x.vals.mode ? kr({ type: "choice", key: "mode", title: "Performance mode", sub: "How hard the sensor works. The names are the maker's. A faster one can use more battery.", value: x.vals.mode, options: MODES, words: m => MODES.find(o => o[0] === m)[1] }) : [])
  ]);
  const wheel = (x, kr, fgrp) => !x.vals.stage ? "" : fgrp("Wheel", kr({ type: "choice", key: "stage", title: "Wheel stage", sub: "How the wheel feels when it turns. Which feel a number has, and how many there are, is set in the maker's app: a higher number may do nothing.", value: x.vals.stage,
    options: ["1", "2", "3", "4", "5", "6"].map(n => [n, n]), words: n => `stage ${n}` }));
  const LIGHTS = { automatic: "Automatic", "0": "Off" };
  const keyLight = (v, kr) => !v.keylight ? "" : fgrp("Lighting", kr({ type: "choice", key: "keylight", title: "Light of the keys",
    sub: "Automatic follows the light around the keyboard. A level stays until you choose something else.", value: v.keylight,
    options: ["automatic", "0", "1", "2", "3", "4", "5", "6", "7"].map(n => [n, LIGHTS[n] || n]), words: n => n === "automatic" ? "automatic" : n === "0" ? "off" : `level ${n}`,
    ...(fv("in.lightoff", "") ? { readOnly: "Another program switched the whole light off, so it can only be read here. Switch it on there first." } : {}) }));
  /* On the page of how deep a key goes, for one key: a switch where depths can be changed. W, A, S and D had it before the first change. */
  const rapid = (d, key, P, v, c, off) => {
    const far = fv("in.moves", ""), fine = d.id === "inq1he", scale = fine ? 100 : 10;
    if (far === "0" || far === "2.55") {
      const w = fv("in.moveswait", ""), can = far === "0";
      return (w ? fwait(`Waiting for ${d.name} to confirm rapid trigger of ${P[key].full} with 0.2 mm down and 0.2 mm up…`) : "")
        + fr("Rapid trigger", can ? "This key has no distances for rapid trigger yet (the keyboard says 0 mm). Set both first; you can change them afterwards."
          : `The keyboard says ${far} mm down and ${far} mm up for this key, and Device Center does not know such distances. Nothing was changed. A report shows what the keyboard says.`,
          can ? `<button class="btn small" ${w || off || c.lock ? "disabled" : ""} data-fx="in.moves:0.2">Set both to 0.2 mm</button>` : `<button class="btn small">Check my device</button>`);
    }    const has = (t, k) => t.split(",").includes(k), was = has("w,a,s,d", key), on = has(v.now, key), k = `${d.id}.rapid`;
    const other = t => { const a = v.now.split(","), b = t.split(","); return [...a, ...b].find(i => a.includes(i) !== b.includes(i)); };
    const say = t => has(t, other(t)) ? `rapid trigger of ${P[other(t)].full}` : `${P[other(t)].full} without rapid trigger`;
    const to = on ? v.now.split(",").filter(i => i !== key).join(",") : `${v.now},${key}`;
    const line = v.wait ? fwait(`Waiting for ${d.name} to confirm ${say(v.wait)}…`)
      : v.bad ? `<div class="status-line err" role="status">${d.name} did not confirm ${say(v.bad)}. Still ${on ? "with" : "without"} rapid trigger. ${fbtn("Try again", fto(k, v.now, v.bad))}</div>` : "";
    return line + fr("Rapid trigger", `Also reacts when the key changes direction further down${fine ? on ? ". Set for this key." : ". Uses the profile default." : on === was ? "" : `. The original is ${was ? "on" : "off"}.`}`,
      fsw(on, fto(k, v.now, to), "Rapid trigger", { pending: !!v.wait, disabled: off || c.lock }))
      + (on ? [["Presses again after", "How far down it must move again"], ["Lets go after", "How far up it must move"]].map(([t, what]) => fr(t, what + (fine ? ". Uses the profile default." : far ? ". The original is 0 mm." : ""), `<span class="row-value">${far || "0.5"} mm</span>`)
        + `<div class="in-slide" style="padding:0 16px 12px"><input type="range" min="${scale / 10}" max="${scale * 2}" value="${Math.round((far || .5) * scale)}" aria-label="${P[key].full}, ${t}" ${off || c.lock ? "disabled" : ""}></div>`).join("") : "");
  };
  const scenes = sc => ({
    "Mice and keyboards: settings that were opened": {
      "unb-move": ["How a mouse follows the table", sc(MOVE)],
      "unb-move-wait": ["Lift-off distance waiting", sc(MOVE, { [MOVE + ".lift"]: "low>high" })],
      "unb-move-failed": ["Straight lines not confirmed", sc(MOVE, { [MOVE + ".straight"]: "off!on" })],
      "unb-sync": ["Motion sync and ripple control", sc(SYNC)],
      "unb-sync-wait": ["Motion sync waiting", sc(SYNC, { [SYNC + ".sync"]: "on>off" })],
      "unb-sync-failed": ["Ripple control not confirmed", sc(SYNC, { [SYNC + ".ripple"]: "off!on" })],
      "unb-helper": ["Linux: asked by the helper program, in case keys come along", sc(CASE)],
      "unb-helper-missing": ["Linux: the helper program is not there", sc(CASE, { "in.state": "noaccess" })],
      "unb-move-three": ["Three heights", sc(THREE)],
      "unb-turn": ["Turning the sensor, and three performance modes", sc(TURN)],
      "unb-turn-set": ["Turned by −5°, eSports", sc(TURN, { [TURN + ".turn"]: "-5", [TURN + ".mode"]: "esports" })],
      "unb-turn-wait": ["Turning waiting", sc(TURN, { [TURN + ".turn"]: "0>12" })],
      "unb-turn-failed": ["Performance mode not confirmed", sc(TURN, { [TURN + ".mode"]: "performance!ultra" })],
      "unb-wheel": ["The stage of a wheel", sc(STAGE)],
      "unb-wheel-wait": ["The stage of a wheel waiting", sc(STAGE, { [STAGE + ".stage"]: "2>4" })],
      "unb-wheel-failed": ["The stage of a wheel not confirmed", sc(STAGE, { [STAGE + ".stage"]: "2!6" })],
      "unb-light": ["The light of an office keyboard", sc(LIT)],
      "unb-light-wait": ["The light of the keys waiting", sc(LIT, { [LIT + ".keylight"]: "automatic>5" })],
      "unb-light-failed": ["The light of the keys not confirmed", sc(LIT, { [LIT + ".keylight"]: "automatic!5" })],
      "unb-below": ["A light below the keys", sc(BELOW, { "in.untried": "1" })],
      "unb-below-failed": ["The light below did not confirm", sc(BELOW, { [BELOW + ".bri.below"]: "60!80", "in.untried": "1" })]
    }
  });
  return { devices, ids: Object.keys(devices), movement, lamps, wheel, keyLight, rapid, scenes };
})();
