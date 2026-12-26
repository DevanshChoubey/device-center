/* What ATK, VXE and VGN mice have beyond the other mice (approved 2026-12-26 by the coordinator, under the owner's delegation): a lift-off
   distance in tenths of a millimetre, the colours of the DPI stages, a list of stages whose number stays,
   and what the page says of the helper program on Linux.
   Loaded before inputs.js, which draws these devices with the same rows as any mouse and asks here for what is new.
   Values are made up. No approved scene uses any of it. Notes: NOTES.md, "ATK, VXE and VGN mice". */
const ATK = (() => {
  const COLOURS = "atkcolours", HEIGHT = "atkheight", FIXED = "atkfixed", SHARED = "atkshared";
  const base = { kind: "mouse", by: "receiver", tone: "#3a9fd0", dpi: { min: 100, max: 26000, step: 50, stages: 8 }, zones: {}, effects: [], speeds: 0 };
  const vals = { dpi: "800", stages: "400,800,1600,3200@1", poll: "1000", sleep: "60", lift: "low", straight: "off", map: "-" };
  const devices = {
    [COLOURS]: { ...base, name: "VXE R1 PRO", pct: 80, noNow: true, vals: { ...vals, colours: "ff3b30,34d058,ff00ff,ffc35c" } },
    /* Its sensor has eleven heights. */
    [HEIGHT]: { ...base, name: "ATK A9 Ultimate", pct: 64, noNow: true, heights: true, vals: { ...vals, lift: "12" } },
    /* Nobody was seen to add or remove a stage on it. */
    [FIXED]: { ...base, name: "VXE R1 S NK", pct: 91, noNow: true, dpi: { min: 200, max: 15000, step: 100, stages: 4, fixed: true }, vals },
    /* Linux: its settings come with the keys that its buttons press, so the helper program asks it. */
    [SHARED]: { ...base, name: "VXE R1 SE+", pct: 72, noNow: true, helper: true, vals: { ...vals, stages: "800,1600,3200@1" } }
  };
  /* The words are those of `access.rs` (`SENDS_KEYS_TOO`, `THROUGH_HELPER`). */
  const missing = "<b>Device Center needs its helper program to ask this mouse, and the program is not installed or was not allowed to start.</b> The .deb package of Device Center installs it, and so do the packages made from that; the Flatpak, the plain archive and a build of your own do not. It is needed because the settings of this mouse come together with the keys that its buttons press. Such keys can reach the helper while it asks the mouse or changes it: it overwrites them, and they never reach Device Center.";
  const through = "The settings of this mouse come together with the keys that its buttons press, so a small helper program asks it. Such keys can reach the helper while it asks the mouse or changes it: it overwrites them, and they never reach Device Center.";
  const mm = v => `${(v / 10).toFixed(1)} mm`;
  const heightRow = (x, kr, title, sub) => kr({ type: "slider", key: "lift", title, sub, value: x.vals.lift, min: 7, max: 17, step: 1, words: mm });
  /* The tiles of the DPI stages, each with its colour; the swatches below are those of a light, for the stage that is open. */
  const colourRows = (d, x, c, { val, fto, status, stages, swatch }) => {
    if (!x.vals.colours) return [];
    const v = val(d, "colours"), k = `${d.id}.colours`, now = v.now.split(","), at = +fv("in.stage", String(stages(val(d, "stages").now).at)), want = v.wait ? v.wait.split(",") : [];
    const name = h => (swatch.find(s => s[0] === h) || [0, "#" + h])[1], put = h => now.map((o, i) => i === at ? h : o).join(",");
    const say = t => { const all = t.split(","), other = (v.wait || v.bad || v.now).split(","), i = all.findIndex((h, j) => h !== (t === v.now ? other : now)[j]); return `stage ${i + 1} ${name(all[i])}`; };
    const own = fv("in.colour", "");
    return [fr("Colours of the stages", "The light shows the colour of the stage in use. Choose a stage to change its colour.", `<span class="row-value">Stage ${at + 1} · ${name(now[at])}</span>`),
      `<div class="in-stages" role="group" aria-label="Colours of the stages">${now.map((h, i) => `<button class="in-stage in-tint" aria-pressed="${i === at}" aria-label="Colour of stage ${i + 1}: ${name(h)}" ${i === at ? "" : `data-fx="in.stage::${i}:"`}><small>Stage ${i + 1}</small><i style="background:#${h}"></i></button>`).join("")}</div>`,
      `<div class="in-colours" role="group" aria-label="Colour of stage ${at + 1}">${swatch.map(([h, n]) => `<button class="in-sw ${want[at] === h && h !== now[at] ? "pending" : ""}" style="--sw:#${h}" aria-label="${n}" title="${n}" aria-pressed="${h === now[at]}" ${c.lock ? "disabled" : h === now[at] ? "" : `data-fx="${fto(k, v.now, put(h))}"`}></button>`).join("")}
        <button class="btn small" aria-expanded="${!!own}" ${c.lock ? "disabled" : ""} data-fx="${own ? "in.colour:::" : `in.colour::${now[at]}:`}">Other colour…</button></div>
      ${own ? `<div class="in-own"><span class="in-own-sw" style="background:#${own}" role="img" aria-label="The colour you are choosing"></span><div>${["Red", "Green", "Blue"].map((n, i) => { const dec = parseInt(own.match(/../g)[i], 16); return `<label class="in-rgb"><span>${n}</span><input type="range" min="0" max="255" value="${dec}" aria-label="${n}" data-inhex="${i}"><b>${dec}</b></label>`; }).join("")}</div><div class="in-own-end"><span class="in-num" role="textbox" tabindex="0" aria-label="Colour as a code">#${own}</span><button class="btn small primary" data-insave="${k}:${v.now}:${put(own)}">Use it</button></div></div>` : ""}`,
      status(d, "colours", say, c)];
  };
  const C = COLOURS, H = HEIGHT, F = FIXED, K = SHARED;
  const scenes = sc => ({ "Mice and keyboards: ATK, VXE and VGN": {
    "atk-colours": ["Colours of the DPI stages", sc(C)],
    "atk-colours-own": ["The colour of a stage, chosen freely", sc(C, { "in.stage": "3", "in.colour": "ffc35c" })],
    "atk-colours-wait": ["The colour of a stage waiting", sc(C, { [C + ".colours"]: "ff3b30,34d058,ff00ff,ffc35c>ff3b30,2f6bff,ff00ff,ffc35c" })],
    "atk-colours-failed": ["The colour of a stage not confirmed", sc(C, { [C + ".colours"]: "ff3b30,34d058,ff00ff,ffc35c!ff3b30,2f6bff,ff00ff,ffc35c" })],
    "atk-height": ["Lift-off distance in tenths of a millimetre", sc(H)],
    "atk-height-wait": ["Lift-off distance waiting", sc(H, { [H + ".lift"]: "12>8" })],
    "atk-height-failed": ["Lift-off distance not confirmed", sc(H, { [H + ".lift"]: "12!8" })],
    "atk-stages-fixed": ["Stages whose number stays", sc(F)],
    "atk-stages-fixed-edit": ["Their values are changed", sc(F, { "in.edit": "400,800,1600,3200@1" })],
    "atk-helper": ["Linux: asked by the helper program, at the end of the page", sc(K)],
    "atk-helper-missing": ["Linux: the helper program is not there", sc(K, { "in.state": "noaccess" })]
  } });
  return { devices, ids: Object.keys(devices), heightRow, colourRows, scenes, missing, through };
})();
