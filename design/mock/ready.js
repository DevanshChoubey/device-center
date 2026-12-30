/* A page for keyboards: ready sets of key depths for games. Loaded after inputs.js, whose hooks it
   wraps: it draws only while a scene of this file is open (S.f.rdy), so every approved scene is as before. Notes: NOTES.md,
   "Ready sets for games". Names are made up; the numbers of the sets are the real proposal. */
const RDY = (() => {
  const at = () => FX() && S.f && S.f.rdy;
  const APEX = "inapexpro", SIX = "inkeys60";
  const go = (k, label, cls = "", off) => `<button class="btn ${cls}" data-fx="rdy::${k}:" ${off ? "disabled" : ""}>${label}</button>`;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="rdy::${o.to}:"` : ""}><span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const val = t => `<span class="row-value">${t}</span>`;
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const lead = t => `<p class="chk-lead">${t}</p>`;
  const acts = (...b) => `<div class="chk-actions">${b.join("")}</div>`;
  const banner = (cls, bold, rest) => `<div class="banner ${cls}" role="status">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest || ""}</span></div>`;
  const spin = t => `<div class="status-line" role="status"><span class="spin-s"></span><span>${t}</span></div>`;
  const chips = (all, on, name, off) => `<span class="chips" role="group" aria-label="${name}">${all.map(t => `<button class="chip" aria-pressed="${t === on}" ${off ? "disabled" : ""}>${t}</button>`).join("")}</span>`;

  /* ---------- Ready sets. Values: our own reasoning, NOTES.md. ---------- */
  const SETS = {
    move: { name: "Quick steps", sub: "Shooters: W A S D react early and let go at once", keys: { w: .8, a: .8, s: .8, d: .8 }, quick: "w,a,s,d", moves: "0.3 mm down, 0.3 mm up",
      why: ["W A S D count as pressed after 0.8 mm", "Early, but deep enough that a resting finger does not walk by itself."], also: ["Rapid trigger for these four, 0.3 mm down and up", "You stop as soon as you begin to let go. Shorter distances can flicker when a finger trembles."] },
    beat: { name: "On the beat", sub: "Rhythm games: D F J K react alike and are ready again fast", keys: { d: 1, f: 1, j: 1, k: 1 }, quick: "d,f,j,k", moves: "0.5 mm down, 0.5 mm up",
      why: ["D F J K count as pressed after 1.0 mm", "All four alike, so that a hit on each feels the same."], also: ["Rapid trigger for these four, 0.5 mm down and up", "The same key can be hit again without letting it go all the way."] },
    calm: { name: "No slips", sub: "Strategy and typing: every key must go deeper", all: 2.6, quick: "", moves: "",
      why: ["Every key counts as pressed after 2.6 mm", "A key that is only touched does nothing."], also: ["Rapid trigger off for every key", "Each press counts once, until the key is let go."] } };
  const cur = () => at().split("-")[1], of = () => SETS[cur()] || SETS.move, OLD = "2.0";
  const NOT = "These sets are a starting point from Device Center, not from the maker of the keyboard. Nobody measured which numbers are best; try them, and change single keys afterwards.";
  const setsPage = d => { const k = at().split("-")[2] || "", s = of();
    if (cur() === "list") return `${head("Ready sets for games")}${lead(NOT)}
      ${k === "back" ? banner("info", "Everything is as it was before the set.", "60 of 60 keys confirmed it.") : k === "on" ? banner("info", "Quick steps is in use.", "Set today at 14:32.") : ""}
      <div class="group" style="margin-top:14px">${Object.entries(SETS).map(([id, x]) => line(x.name, x.sub, k === "on" && id === "move" ? val("In use") : "", { to: `r-${id}-${k === "on" && id === "move" ? "done" : ""}` })).join("")}</div>
      ${k === "on" ? acts(go("r-move-undo", "Put back what was there before")) : ""}
      <p class="footnote">Choosing one shows what it changes. Nothing is sent before you press "Use it". No set uses "Last key wins", which some games forbid.</p>`;
    const h = INP.kit(d), P = h.partsOf(d), to = id => s.all ? s.all.toFixed(1) : s.keys[id] ? s.keys[id].toFixed(1) : OLD, done = k === "done" || k === "some", stay = k === "some" ? ["d"] : [];
    const ids = h.rowsOf(d).flat().filter(Boolean).map(q => q.id), n = ids.filter(i => !P[i].why && to(i) !== OLD).length;
    const draw = h.board(q => { const is = to(q.id) !== OLD && !P[q.id].why, now = stay.includes(q.id) ? OLD : to(q.id); return { cls: `deep ${is && !stay.includes(q.id) ? "changed" : ""} ${k === "wait" && is ? "pending" : ""}`, aria: `${P[q.id].full}, ${P[q.id].why ? "stays as it is" : is ? done ? `${now} millimetres` : `now ${OLD}, then ${now} millimetres` : `${OLD} millimetres, stays`}`, html: `<span>${q.l}</span><small>${P[q.id].why ? OLD : now}</small>` }; }, h.rowsOf(d));
    const told = { wait: spin(`Waiting for ${d.name} to confirm 2 of ${n} keys…`), undo: spin(`Putting back what ${n} keys had…`),
      some: `<div class="status-line err" role="status">${d.name} took it for W, A and S, but not for D. D is still at ${OLD} mm, without rapid trigger. ${fbtn("Try again", "rdy::r-move-wait:")}</div>`,
      undofailed: `<div class="status-line err" role="status">${d.name} did not confirm it for D. The others have back what they had. ${fbtn("Try again", "rdy::r-move-undo:")}</div>` }[k] || "";
    const busy = k === "wait" || k === "undo", off = k === "unplugged", on = done || k === "undo" || k === "undofailed" || k === "touched";
    return `${head(s.name)}${lead(`${s.sub}.`)}
      ${off ? banner("warn", "The keyboard is unplugged.", "Plug it in to use a set.") : k === "done" ? banner("info", `${s.name} is in use.`, `${n} of ${n} keys confirmed it.`) : k === "touched" ? banner("info", `${s.name} is in use, and W was changed after it.`, "Putting back also puts W back to what it had before the set.") : ""}
      <div class="group-title">${on ? "What the keys have" : "What the keys will have"}</div><div class="group"><div class="in-draw">${draw}</div><div class="in-legend"><i></i>${s.all ? "Every key but Fn, which stays as it is" : `${n} keys, the others stay as they are`}<span>The number is the depth in millimetres.</span></div></div>
      ${grp("What it changes", [line(s.why[0], s.why[1], val(on ? `${OLD} mm before` : `${OLD} mm now`)), k === "norapid" ? line("Rapid trigger is left out", "This keyboard has none that Device Center can change.") : line(s.also[0], s.also[1], val(on ? "Off before" : "Off now"))])}
      ${told ? `<div class="group" style="margin-top:14px">${told}</div>` : ""}
      ${acts(on ? go("r-move-undo", "Put back what was there before", "primary", busy) : go(`r-${cur()}-wait`, "Use it", "primary", busy || off), on ? "" : go("r-list-", "Not now", "", busy))}
      <p class="footnote">What every key has now is saved on this computer first, and one button puts all of it back. The keyboard keeps the set in the profile in use, also on another computer. A starting point from Device Center, not from the maker. A change counts only when the keyboard confirms it.</p>`; };

  const wrap = (name, f) => { const was = INP[name]; INP[name] = d => at() ? f(d, was) : was(d); };
  wrap("sub", (d, was) => S.sub === "in-ready" ? setsPage(d) : at() === "deeprow" ? was(d).replace(/<p class="footnote">/, `<div class="group-title"> </div><div class="group">${row({ title: "Ready sets for games", sub: "Three starting points for depth and rapid trigger", link: true, go: "sub:in-ready" })}</div><p class="footnote">`) : was(d));
  wrap("bar", (d, was) => S.sub !== "in-ready" ? was(d) : `<button class="back" data-go="home">${I.back}Home</button>${S.sub === "in-ready" && cur() !== "list" ? `<button class="back in-up" data-fx="rdy::r-list-:">${I.back}<span>Ready sets</span></button>` : `<button class="back in-up" data-go="${S.sub === "in-ready" ? "sub:in-depth" : `dev:${d.id}`}">${I.back}<span>${S.sub === "in-ready" ? "Key depth" : d.name}</span></button>`}`);
  const V = (dev, sub, f, more = {}) => ({ view: "device", dev, ...(sub ? { sub } : {}), f: { bat: "bat-inputs", "in.dev": dev, rdy: f, ...more } });
  const s = k => V(APEX, "in-screen", `s-${k}`), r = k => V(SIX, "in-ready", `r-${k}`);
  Object.assign(INP.scenes, {
    "Mice and keyboards: ready sets for games": { "rdy-row": ["The row on the page about depth", V(SIX, "in-depth", "deeprow")], "rdy-list": ["The sets", r("list-")], "rdy-move": ["Quick steps, before it is used", r("move-")], "rdy-beat": ["On the beat", r("beat-")], "rdy-calm": ["No slips", r("calm-")], "rdy-norapid": ["A keyboard without rapid trigger", r("move-norapid")], "rdy-wait": ["Waiting", r("move-wait")], "rdy-done": ["In use", r("move-done")], "rdy-some": ["One key did not take it", r("move-some")],
      "rdy-touched": ["A key was changed after it", r("move-touched")], "rdy-undo": ["Going back", r("move-undo")], "rdy-undo-failed": ["One key did not go back", r("move-undofailed")], "rdy-list-back": ["Everything is back", r("list-back")], "rdy-list-on": ["The list while one is in use", r("list-on")], "rdy-unplugged": ["Unplugged", r("move-unplugged")] } });
  return {};
})();
