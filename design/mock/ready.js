/* Two pages for keyboards: a picture on the screen of an Apex keyboard, and ready sets of key depths for games. Loaded after inputs.js, whose hooks it
   wraps: it draws only while a scene of this file is open (S.f.rdy), so every approved scene is as before. Notes: NOTES.md, "A picture on the
   keyboard's screen" and "Ready sets for games". Names and pictures are made up; the numbers of the sets are the real proposal. */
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

  /* ---------- The picture: 128 dots by 40, each on or off. ---------- */
  const dots = swap => { let out = ""; const W = 128, H = 40;
    for (let y = 0; y < H; y++) for (let x = 0; x < W; x++) {
      const sun = (x - 98) ** 2 + (y - 13) ** 2 < 64, far = y > 30 - 12 * Math.max(0, 1 - Math.abs(x - 34) / 26), near = y > 34 - 15 * Math.max(0, 1 - Math.abs(x - 66) / 30);
      const on = sun || (near ? (x + y) % 4 === 0 : far ? (x + y) % 2 === 0 : false);
      if (on !== swap) out += `M${x} ${y}h1v1h-1z`; }
    return `<svg viewBox="-2 -2 132 44" role="img" aria-label="How the picture will look: 128 by 40 dots" style="display:block;width:100%;max-width:528px;margin:14px auto;background:#050607;border-radius:8px" shape-rendering="crispEdges"><path d="${out}" fill="#e9eef2"/></svg>`; };
  const none = `<div style="max-width:528px;margin:14px auto;aspect-ratio:3;border:1px dashed currentColor;border-radius:8px;opacity:.45;display:grid;place-items:center">No picture chosen</div>`;
  const screenPage = d => { const k = at().slice(2), has = k !== "start" && k !== "unread", busy = k === "sending" || k === "returning", up = ["sent", "returning", "backfailed", "left"].includes(k), tells = !["silentback", "untried"].includes(k);
    const told = { sending: spin("Sending the picture…"),
      sent: `<div class="status-line" role="status">Sent at 14:32. The keyboard does not say whether it shows it. Its own screen comes back at 14:42.</div>`,
      failed: `<div class="status-line err" role="status">Could not be sent: the keyboard was unplugged. Its own screen is back once it is plugged in.</div>`,
      returning: spin("Giving the screen back…"),
      back: `<div class="status-line" role="status">The keyboard confirmed that it has its own screen back.</div>`,
      silentback: `<div class="status-line" role="status">The screen was given back at 14:42. The keyboard does not say whether it took it.</div>`,
      backfailed: `<div class="status-line err" role="status">${d.name} did not confirm that it has its own screen back. ${fbtn("Try again", "rdy::s-returning:")} Unplugging it brings it back, too.</div>` }[k] || "";
    return `${head("Picture on the screen")}${lead("Shows a picture of yours on the small screen of the keyboard for a while.")}
      ${k === "left" ? banner("warn", "A picture may still be on the screen.", "Device Center was not closed as usual while one was shown. Give the screen back, or unplug the keyboard.") : ""}
      ${k === "another" ? banner("info", "Another program shows a picture on this screen now.", "It is dcx, or Device Center once more, and gives the screen back itself.") : ""}
      ${k === "unread" ? banner("warn", "This picture could not be opened.", "This is not a PNG. Save it as PNG first.") : ""}
      <div class="group-title">The picture</div><div class="group"><div style="padding:0 16px">${has ? dots(k === "swapped") : none}</div>
        ${line(has ? "holiday.png" : "Choose a picture", has ? "Made to fit: black and white, 128 by 40 dots" : "PNG. It is made to fit: black and white, 128 by 40 dots", go("s-ready", has ? "Another one…" : "Choose…", "small", busy))}
        ${has ? line("Swap light and dark", "", `<button class="switch ${k === "swapped" ? "on" : ""}" role="switch" aria-checked="${k === "swapped"}" aria-label="Swap light and dark" ${busy ? "disabled" : ""} data-fx="rdy::${k === "swapped" ? "s-ready" : "s-swapped"}:"></button>`) : ""}</div>
      ${grp("For how long", [`<div class="row noicon side"><span class="row-main"><span class="row-title">The keyboard's own screen comes back after</span><span class="row-sub">A picture that stays for hours can leave a mark on such a screen</span></span></div><div class="f-pick">${chips(["1 minute", "10 minutes", "1 hour"], "10 minutes", "The keyboard's own screen comes back after", !has || busy || up)}</div>`])}
      ${told ? `<div class="group" style="margin-top:14px">${told}</div>` : ""}
      ${acts(up ? go("s-returning", "Give the screen back", "primary", busy) : go("s-sending", "Show it", "primary", !has || busy || k === "another"))}
      <p class="footnote">Nothing is stored: the picture that is stored in the keyboard stays there, and as far as we know yours is gone after unplugging. Your file stays on this computer, and Device Center does not keep a copy. The screen is also given back when Device Center is closed. ${k === "untried" ? "As far as we know, nobody has tried this on this model yet." : tells ? "Others have done this on this model; we have not." : "Others have shown pictures on this model; we have not."}</p>`; };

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
    const late = k === "cut" ? ids.slice(23) : [];
    const draw = h.board(q => { const is = to(q.id) !== OLD && !P[q.id].why, behind = stay.includes(q.id) || late.includes(q.id), now = behind ? OLD : to(q.id); return { cls: `deep ${is && !behind ? "changed" : ""} ${k === "wait" && is ? "pending" : ""}`, aria: `${P[q.id].full}, ${P[q.id].why ? "stays as it is" : is ? done ? `${now} millimetres` : `now ${OLD}, then ${now} millimetres` : `${OLD} millimetres, stays`}`, html: `<span>${q.l}</span><small>${P[q.id].why ? OLD : now}</small>` }; }, h.rowsOf(d));
    const told = { wait: spin(`Waiting for ${d.name} to confirm 2 of ${n} keys…`), undo: spin(`Putting back what ${n} keys had…`),
      some: `<div class="status-line err" role="status">${d.name} took it for W, A and S, but not for D. D is still at ${OLD} mm, without rapid trigger. ${fbtn("Try again", "rdy::r-move-wait:")}</div>`,
      cut: `<div class="status-line err" role="status">${d.name} stopped answering. 23 of ${n} keys have the set, the others are as they were. ${fbtn("Go on", `rdy::r-${cur()}-wait:`)}</div>`,
      undofailed: `<div class="status-line err" role="status">${d.name} did not confirm it for D. The others have back what they had. ${fbtn("Try again", "rdy::r-move-undo:")}</div>` }[k] || "";
    const cut = k === "cut", busy = k === "wait" || k === "undo", off = k === "unplugged", on = done || k === "undo" || k === "undofailed" || k === "touched" || cut;
    return `${head(s.name)}${lead(`${s.sub}.`)}
      ${off ? banner("warn", "The keyboard is unplugged.", "Plug it in to use a set.") : k === "done" ? banner("info", `${s.name} is in use.`, `${n} of ${n} keys confirmed it.`) : k === "touched" ? banner("info", `${s.name} is in use, and W was changed after it.`, "Putting back also puts W back to what it had before the set.") : ""}
      <div class="group-title">${on ? "What the keys have" : "What the keys will have"}</div><div class="group"><div class="in-draw">${draw}</div><div class="in-legend"><i></i>${s.all ? "Every key but Fn, which stays as it is" : `${n} keys, the others stay as they are`}<span>The number is the depth in millimetres.</span></div></div>
      ${grp("What it changes", [line(s.why[0], s.why[1], val(on ? `${OLD} mm before` : `${OLD} mm now`)), k === "norapid" ? line("Rapid trigger is left out", "This keyboard has none that Device Center can change.") : line(s.also[0], s.also[1], val(on ? "Off before" : "Off now"))])}
      ${told ? `<div class="group" style="margin-top:14px">${told}</div>` : ""}
      ${acts(on ? go("r-move-undo", "Put back what was there before", "primary", busy) : go(`r-${cur()}-wait`, s.all ? `Use it for ${n} keys` : "Use it", "primary", busy || off), on ? "" : go("r-list-", "Not now", "", busy))}
      <p class="footnote">What every key has now is saved on this computer first, and one button gives each key its own old value back. The keyboard keeps the set in the profile in use, also on another computer. A starting point from Device Center, not from the maker. A change counts only when the keyboard confirms it.</p>`; };

  const wrap = (name, f) => { const was = INP[name]; INP[name] = d => at() ? f(d, was) : was(d); };
  wrap("sub", (d, was) => S.sub === "in-screen" ? screenPage(d) : S.sub === "in-ready" ? setsPage(d) : at() === "deeprow" ? was(d).replace(/<p class="footnote">/, `<div class="group-title"> </div><div class="group">${row({ title: "Ready sets for games", sub: "Three starting points for depth and rapid trigger", link: true, go: "sub:in-ready" })}</div><p class="footnote">`) : was(d));
  wrap("page", (d, was) => at() !== "row" ? was(d) : was(d).replace(/<div class="group-title">Keys<\/div>/, m => `${grp("Screen", [row({ title: "Picture on the screen", sub: "Shows one of your pictures for a while. Nothing is stored", link: true, go: "sub:in-screen" })])}${m}`));
  wrap("bar", (d, was) => S.sub !== "in-screen" && S.sub !== "in-ready" ? was(d) : `<button class="back" data-go="home">${I.back}Home</button>${S.sub === "in-ready" && cur() !== "list" ? `<button class="back in-up" data-fx="rdy::r-list-:">${I.back}<span>Ready sets</span></button>` : `<button class="back in-up" data-go="${S.sub === "in-ready" ? "sub:in-depth" : `dev:${d.id}`}">${I.back}<span>${S.sub === "in-ready" ? "Key depth" : d.name}</span></button>`}`);
  const V = (dev, sub, f, more = {}) => ({ view: "device", dev, ...(sub ? { sub } : {}), f: { bat: "bat-inputs", "in.dev": dev, rdy: f, ...more } });
  const s = k => V(APEX, "in-screen", `s-${k}`), r = k => V(SIX, "in-ready", `r-${k}`);
  Object.assign(INP.scenes, {
    "Mice and keyboards: a picture on the screen": { "scr-row": ["The row on the page of the keyboard", V(APEX, "", "row")], "scr-start": ["No picture yet", s("start")], "scr-unread": ["Not a picture", s("unread")], "scr-ready": ["Chosen", s("ready")], "scr-swapped": ["Light and dark swapped", s("swapped")], "scr-sending": ["Sending", s("sending")], "scr-sent": ["Sent", s("sent")], "scr-failed": ["Could not be sent", s("failed")],
      "scr-returning": ["Giving the screen back", s("returning")], "scr-back": ["Back, confirmed", s("back")], "scr-back-silent": ["Back, on a keyboard that does not say so", s("silentback")], "scr-back-failed": ["Back, not confirmed", s("backfailed")], "scr-left": ["After a crash, where no file can be locked", s("left")], "scr-another": ["Another program shows one", s("another")], "scr-untried": ["A model nobody tried it on", s("untried")] },
    "Mice and keyboards: ready sets for games": { "rdy-row": ["The row on the page about depth", V(SIX, "in-depth", "deeprow")], "rdy-list": ["The sets", r("list-")], "rdy-move": ["Quick steps, before it is used", r("move-")], "rdy-beat": ["On the beat", r("beat-")], "rdy-calm": ["No slips", r("calm-")], "rdy-norapid": ["A keyboard without rapid trigger", r("move-norapid")], "rdy-wait": ["Waiting", r("move-wait")], "rdy-done": ["In use", r("move-done")], "rdy-some": ["One key did not take it", r("move-some")],
      "rdy-cut": ["The keyboard stopped answering in the middle", r("calm-cut")], "rdy-touched": ["A key was changed after it", r("move-touched")], "rdy-undo": ["Going back", r("move-undo")], "rdy-undo-failed": ["One key did not go back", r("move-undofailed")], "rdy-list-back": ["Everything is back", r("list-back")], "rdy-list-on": ["The list while one is in use", r("list-on")], "rdy-unplugged": ["Unplugged", r("move-unplugged")] } });
  return {};
})();
