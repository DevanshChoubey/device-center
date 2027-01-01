/* The colour of each key, for several keys at once. The approved page `nine-colours` (try-it.js) with the row of choices of "Key depth" above the keyboard and one row more: whether the
   keyboard shows these colours now. Loaded before inputs.js, whose helpers it is given. Values are made up. Notes: NOTES.md, "Colour of each key". State: in.sel as in magnetic.js,
   kc.has and kc.draft "w=ff3b30_a=ff3b30" (what differs from the original; the draft is not sent yet), kc.shown "no" while another effect is on and "here" when it was chosen here, kc.step wait | bad | showwait | showbad | oldwait. */
const KCO = (() => {
  const ORIG = "2f6bff", NAMES = { ff3b30: "Red", ff9500: "Orange", ffd60a: "Yellow", "34d058": "Green", "32d5e6": "Cyan", "2f6bff": "Blue", a855f7: "Purple", ffffff: "White" };
  const read = t => Object.fromEntries((t || "").split("_").filter(Boolean).map(x => x.split("="))), write = m => Object.entries(m).map(([k, v]) => `${k}=${v}`).join("_");
  const nameOf = h => NAMES[h] || `#${h}`, list = a => a.length < 2 ? a.join("") : `${a.slice(0, -1).join(", ")} and ${a.at(-1)}`;
  const page = (d, { ui, board, rowsOf, partsOf, banner, isOld, offNote, ICO }) => {
    const old = isOld(d), ids = rowsOf(d).flat().filter(Boolean).map(q => q.id), P = partsOf(d), raw = MAG.chosen(), sel = raw === "one" ? [fv("in.key", "w")] : raw === "all" ? ids : raw === "none" ? [] : raw.split(",");
    const has = read(fv("kc.has", "")), draft = fv("kc.draft", "") ? read(fv("kc.draft")) : null, step = fv("kc.step", ""), wait = step === "wait", now = id => (draft || has)[id] || ORIG, was = id => has[id] || ORIG;
    const toSend = draft ? ids.filter(i => now(i) !== was(i)) : [], n = ids.filter(i => was(i) !== ORIG).length, off = old || wait || step === "showwait" || step === "oldwait" || !sel.length;
    const title = raw === "all" ? `All ${ids.length} keys` : !sel.length ? "No key is chosen" : sel.length <= 4 ? list(sel.map(i => P[i].full)) : `${sel.length} keys`;
    const cs = [...new Set(sel.map(now))], one = cs.length === 1 ? cs[0] : "", first = [...new Set(sel.map(was))];
    const put = h => { const m = { ...(draft || has) }; sel.forEach(i => { if (h === ORIG) delete m[i]; else m[i] = h; }); return `kc.draft:::kc.draft:${write(m) || "none"}`; };
    const pick = id => raw === "one" ? ui("key", id) : ui("sel", (sel.includes(id) ? sel.filter(i => i !== id) : ids.filter(i => sel.includes(i) || i === id)).join(",") || "none");
    const draw = board(q => ({ on: sel.includes(q.id), cls: toSend.includes(q.id) && wait ? "pending" : "", style: `box-shadow: inset 0 -5px 0 #${now(q.id)}${sel.includes(q.id) && raw !== "all" ? ", 0 0 0 2px var(--tone)" : ""}`, aria: `${q.full}, ${nameOf(now(q.id)).toLowerCase()}`, fx: pick(q.id), html: `<span>${q.l}</span>` }), rowsOf(d));
    const keys = k => k === 1 ? "1 key" : `${k} keys`;
    const line = wait ? fwait(`Waiting for ${d.name} to confirm ${keys(toSend.length)}…`) : step === "bad" ? ferr(`${d.name} did not confirm the colours. The drawing has what you chose; the keyboard still has the old ones.`, "kc.step:wait") : "";
    const foot = toSend.length ? `<div class="group" style="margin-top:12px"><div class="in-foot"><span>${wait ? "Sent, not confirmed yet." : `Not sent yet: ${keys(toSend.length)}. The keyboard stores them all at once when you save.`}</span><button class="btn small" ${wait ? "disabled" : ""} data-fx="kc.draft:">Cancel</button><button class="btn small primary" ${wait || old ? "disabled" : ""} data-fx="kc.step:wait">Save</button></div>${line}</div>` : "";
    const shown = fv("kc.shown", "") !== "no", other = fv("kc.shown", "") === "here", eff = step === "oldwait";
    const show = fr(shown ? "The keyboard shows these colours" : "The keyboard shows something else", shown ? `Its effect is "Colour of each key".` : `Its effect is another one now. These colours are seen while it is "Colour of each key".`, shown && !other ? "" : `<button class="btn small" ${off && sel.length ? "disabled" : ""} data-fx="kc.step:${other ? "oldwait" : "showwait"}">${other ? "Put the old effect back" : "Show them"}</button>`)
      + (step === "showwait" || eff ? fwait(`Waiting for ${d.name} to confirm the effect…`) : step === "showbad" ? ferr(`${d.name} did not confirm the effect. It still has the other one.`, "kc.step:showwait") : "");
    return `${banner(d)}<div class="group-title">Colour of each key</div><div class="group">${MAG.which(ui)}<div class="in-draw">${draw}</div><div class="in-legend">${n ? `<i></i>${n} changed` : "Nothing is changed here"}<span>Choose a key in the drawing.</span></div></div>
      ${fgrp(title, [fr(!sel.length ? "Choose keys in the drawing first" : one ? `${draft && toSend.length ? "Chosen" : "Has now"}: ${nameOf(one).toLowerCase()}` : "These keys have different colours", !sel.length ? "" : one && first.length === 1 && was(sel[0]) === ORIG && one === ORIG ? "Not changed here." : `${sel.length === 1 ? "The original is" : "Their originals are"} ${nameOf(ORIG).toLowerCase()}.`, `<button class="btn small in-back" ${off || sel.every(i => now(i) === ORIG) ? "disabled" : ""} data-fx="${put(ORIG)}">${ICO.back}Put the original${sel.length > 1 ? "s" : ""} back</button>`),
        `<div class="in-colours" role="group" aria-label="Colour">${Object.entries(NAMES).map(([h, l]) => `<button class="in-sw" style="--sw:#${h}" aria-label="${l}" title="${l}" aria-pressed="${one === h}" ${off ? "disabled" : ""} data-fx="${put(h)}"></button>`).join("")}<button class="btn small" ${off ? "disabled" : ""}>Other colour…</button></div>`])}
      ${foot}${fv("kc.light", "") ? fgrp("Brightness", [fr("Now 50%", "", `<button class="btn small" ${off ? "disabled" : ""}>Put it back</button>`) + `<div class="in-older">One click saves all the lights of the profile: colours or brightness that another program chose and did not save are kept too, or replaced.</div><div class="f-pick" style="padding-top:0"><span class="chips" role="group" aria-label="Brightness">${["25%", "50%", "75%", "100%"].map(l => `<button class="chip" aria-pressed="${l === "50%"}">${l}</button>`).join("")}</span></div>`]) + `<p class="footnote">These colours are seen while the effect is the one for single colours, which is chosen in the maker's app. Saving stores all the lights of the profile, so colours or brightness that another program chose and did not save are kept too, or replaced.</p>` : fgrp("On the keyboard", [show])}
      ${fv("kc.zones", "") ? zones(n, off) : ""}
      <p class="footnote">${old ? `Values from 14:29. ${offNote(d)}` : "The keyboard keeps this itself, also on another computer. How bright the keys are is the brightness on the page before. Its memory takes only so many saves, so choose all colours first. As far as we know, nobody has tried to change the colours of single keys on this model yet. A change counts only when the keyboard confirms it."}</p>`; };
  /* "Zones" (2027-01-01, keyboards that have them): the keys of each zone, its effect and colour, and whether the keyboard shows them. A change is stored at once. */
  const EFFECTS = ["One colour", "Breathing", "All colours", "Colours that move", "Heat of typing", "Lights a pressed key", "Splash from a key"];
  const zoneRows = (n, title, sub, on, colour) => fr(title, sub, "") + `<div class="f-pick" style="padding-top:0"><span class="chips" role="group" aria-label="${title}">${EFFECTS.map(e => `<button class="chip" aria-pressed="${e === on}">${e}</button>`).join("")}</span></div><div class="in-colours" role="group" aria-label="Colour of zone ${n}">${Object.entries(NAMES).map(([h, l]) => `<button class="in-sw" style="--sw:#${h}" aria-label="${l}" aria-pressed="${h === colour}"></button>`).join("")}<button class="btn small">Other colour…</button></div>`;
  const zones = (n, off) => fgrp("Zones", [fr("Put the chosen keys in", "", `<button class="btn small" ${off ? "disabled" : ""}>Zone 1</button> <button class="btn small" ${off ? "disabled" : ""}>Zone 2</button>`)
    + zoneRows(1, "Zone 1: All colours", "80 keys in it. Another effect takes turns with it, set in the maker's app; choosing one here takes that out.", "All colours", "0a84ff")
    + zoneRows(2, "Zone 2: One colour", "4 keys in it.", "One colour", "34c759")
    + fr("The keyboard shows something else", "", `<button class="btn small">Put the zones back</button> <button class="btn small">Show them</button>`)])
    + `<p class="footnote">The keyboard keeps this itself. A change is stored at once, and what the keyboard had before the first one here is kept on this computer. As far as we know, nobody has tried to change the zones of this model with another program than the maker's.</p>`;
  const scenes = (sc, dev) => { const WASD = "w,a,s,d", red = "w=ff3b30_a=ff3b30_s=ff3b30_d=ff3b30", s = f => sc(dev, f, { sub: "in-colours" });
    return { "Mice and keyboards: the colour of each key": {
      "in-colours": ["One key, nothing changed", s({})],
      "in-colours-draft": ["W A S D: chosen, not sent yet", s({ "in.sel": WASD, "kc.draft": red })],
      "in-colours-wait": ["Waiting", s({ "in.sel": WASD, "kc.draft": red, "kc.step": "wait" })],
      "in-colours-failed": ["Not confirmed", s({ "in.sel": WASD, "kc.draft": red, "kc.step": "bad" })],
      "in-colours-set": ["Confirmed, and another effect is on", s({ "in.sel": WASD, "kc.has": red, "kc.shown": "no" })],
      "in-colours-shown": ["Shown here: the old effect can be put back", s({ "in.sel": WASD, "kc.has": red, "kc.shown": "here" })],
      "in-colours-mixed": ["All keys: they have different colours", s({ "in.sel": "all", "kc.has": red })],
      "in-colours-unplugged": ["Unplugged", s({ "in.sel": WASD, "kc.has": red, "in.state": "unplugged" })],
      "in-colours-zones": ["A keyboard with zones", s({ "kc.zones": "yes" })],
      "in-colours-brightness": ["A Wooting: brightness here, and no effect to tell", s({ "kc.light": "yes" })] } }; };
  return { page, scenes };
})();
