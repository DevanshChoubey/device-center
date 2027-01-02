/* Magnetic keys: how deep they must go and rapid trigger, for several keys at once. The page of one key is `deepPage` in inputs.js; both have the same
   row of choices above the keyboard. Loaded before inputs.js, whose helpers it is given. Values are made up. Notes: NOTES.md, "Several magnetic keys at once". */
const MAG = (() => {
  const WASD = "w,a,s,d", ORIG = "2.0", TOP = 3.4, FAST = WASD.split(",");
  const list = a => a.length < 2 ? a.join("") : `${a.slice(0, -1).join(", ")} and ${a.at(-1)}`;
  const few = a => a.length <= 4 ? list(a) : `${a.slice(0, 3).join(", ")} and ${a.length - 3} more`;
  const chosen = () => fv("in.sel", "one");
  /* One key is as before. A click on a key in "W A S D" or "All keys" goes on from there as "Several". */
  const which = ui => { const raw = chosen(), now = raw === "one" || raw === WASD || raw === "all" ? raw : "own";
    const chip = (id, l, to) => `<button class="chip" aria-pressed="${now === id}" ${now === id ? "" : `data-fx="${ui("sel", to || id)}"`}>${l}</button>`;
    return `<div class="in-cats"><span class="chips" role="group" aria-label="Which keys">${chip("one", "One key")}${chip(WASD, "W A S D")}${chip("own", "Several", fv("in.key", "w"))}${chip("all", "All keys")}</span></div>`; };

  /* A keyboard that forgets a change without power, and that can keep it when asked to (Razer Huntsman V3 Pro). in.keep: lost, wait, kept, failed. */
  const keep = (d, n, locked) => { const k = fv("in.keep", ""); if (!k) return "";
    const waits = k === "wait", kept = k === "kept", keys = n === 1 ? "1 key reacts" : `${n} keys react`;
    return `<div class="group-title">When it is unplugged</div><div class="group">${fr(kept ? "The keyboard has kept it" : "Keep it in the keyboard", kept ? "Its keys react like this also after it was unplugged, and on another computer." : n ? `${keys} differently from what the keyboard has stored. Without this, that is gone when it is unplugged.` : "There is nothing to keep: the keys react as the keyboard has stored it.",
      kept ? "" : `<button class="btn small" ${locked || waits || !n ? "disabled" : ""} data-fx="in.keep:wait">Keep it</button>`)}${waits ? fwait(`Waiting for ${d.name} to keep how ${n} keys react…`) : k === "failed" ? ferr(`${d.name} did not confirm that it keeps this. How its keys react now has not changed.`, "in.keep:wait") : ""}</div>`; };

  /* The dead zone at the bottom (RongYuan); and where a key counts as let go, only for one key and only after a yes in "Try it" (in.rel). That one is only used without rapid trigger, so it is not there with it. State: in.ends, in.rel, in.bottom, in.endwait, in.endbad. */
  const ends = (d, these, fast, off) => { if (fv("in.ends", "") !== "1") return "";
    const rel = fv("in.rel", ""), bot = fv("in.bottom", "0.3"), w = fv("in.endwait", ""), bad = fv("in.endbad", ""), most = (3.3 - parseFloat(bot.split(" to ").at(-1))).toFixed(1), zone = Math.min(1, 3.3 - parseFloat(rel || "2.8")).toFixed(1);
    const slider = (t, sub, v, min, max, caps) => { const mixed = v.includes(" to "); return fr(t, mixed ? `${sub}. The slider gives them all the same.` : sub, `<span class="row-value">${v} mm</span>`)
      + `<div class="in-slide" style="padding:0 16px 12px"><input type="range" class="${mixed ? "nothumb" : ""}" min="${min * 10}" max="${max * 10}" value="${mixed ? min * 10 : Math.round(v * 10)}" aria-label="${these}, ${t}" ${off || w ? "disabled" : ""}><span class="in-ends"><i>${caps[0]}</i><i>${caps[1]}</i></span></div>`; };
    const say = x => { const [what, v] = x.split(":"); return what === "rel" ? `that ${these} has ${v} mm for letting go` : `a dead zone of ${v} mm at the bottom of ${these}`; }, still = x => x.startsWith("rel") ? `${rel} mm` : `${bot} mm`;
    const top = fv("in.top", ""), first = top ? `<div class="group-title">At the top</div><div class="group">${slider("Dead zone at the top", "The first bit of the way, in which nothing counts. Opened by you with \"Try it\".", top, 0, 1, ["None", "1.0 mm"])}</div>` : "";
    return `${first}<div class="group-title">${rel && !fast ? "Letting go, and the bottom" : "At the bottom"}</div><div class="group">${w ? fwait(`Waiting for ${d.name} to confirm ${say(w)}…`) : bad ? `<div class="status-line err" role="status">${d.name} did not confirm ${say(bad)}. Still ${still(bad)}. ${fbtn("Try again", `in.endbad:::in.endwait:${bad}`)}</div>` : ""}
      ${fast || !rel ? "" : slider("Number for letting go", "It is not known for certain whether it counts from the top or from the bottom. Opened by you with \"Try it\".", rel, .1, most, ["0.1 mm", `${most} mm`])}
      ${slider("Dead zone at the bottom", `The last bit of the way, in which small movements do not count${zone < 1 ? `. It ends at ${zone} mm: with the number for letting go${bot.includes(" to ") ? "" : ` (${rel || "2.8"} mm)`} it is never more than 3.3 mm` : ""}`, bot, 0, zone, ["None", `${zone} mm`])}</div>`; };

  const profileNote = "These are the settings read back from the profile. Restoring keys puts back their original settings, including which ones follow the profile. The profile default has its own restore button. As far as we know, nobody has tried to change how deep a key of this model must go, or its rapid trigger, yet. A change counts only when the keyboard confirms it.";
  const profile = (d, locked) => d.id !== "inq1he" ? "" : `<div class="group-title">Profile default actuation</div><div class="group">
    ${fr("2.0 mm", "Only keys that use the profile default follow this value. Reselect the profile to apply a new default.", "")}
    <div class="in-slide" style="display:flex;gap:10px;align-items:center;padding:0 16px 12px"><input type="range" min="10" max="340" value="200" aria-label="Profile default actuation" ${locked ? "disabled" : ""}><span>2.00&nbsp;mm</span><button class="btn small" disabled>Apply</button></div></div>`;
  const page = (d, h) => {
    const fine = d.id === "inq1he", scale = fine ? 100 : 10;
    const { ctx, val, ui, parse, join, board, rowsOf, partsOf, banner, isOld, offNote, ICO } = h;
    const c = ctx(d), v = val(d, "depth"), r = val(d, "rapid"), P = partsOf(d), ids = rowsOf(d).flat().filter(Boolean).map(q => q.id), can = ids.filter(i => !P[i].why), k = `${d.id}.depth`;
    const depthOf = t => { const m = parse(t, ","); return id => m[id] || ORIG; }, at = depthOf(v.now), raw = chosen(), sel = raw === "all" ? can : raw === "none" ? [] : raw.split(","), full = a => a.map(i => P[i].full);
    const odd = fv("in.odd", "").split(",").filter(i => sel.includes(i)), quick = sel.filter(i => !odd.includes(i)), locked = c.lock || !!v.wait || !!r.wait || !sel.length;
    const put = to => join(Object.fromEntries(ids.map(i => [i, sel.includes(i) ? to : at(i)]).filter(([, x]) => x !== ORIG)), ",");
    const vals = [...new Set(sel.map(at))].sort(), one = vals.length === 1 ? vals[0] : null, changed = ids.filter(i => at(i) !== ORIG), some = sel.some(i => at(i) !== ORIG) || !!fv("in.changed", "");
    const title = raw === "all" ? `All ${can.length} keys` : !sel.length ? "No key is chosen" : sel.length <= 4 ? list(full(sel)) : `${sel.length} keys`, these = sel.length <= 4 ? title : `${sel.length} keys`;
    const toggle = id => { const s = sel.includes(id) ? sel.filter(i => i !== id) : ids.filter(i => sel.includes(i) || i === id); return ui("sel", s.join(",") || "none"); };
    const want = v.wait ? depthOf(v.wait) : null, waits = i => want ? want(i) !== at(i) : !!r.wait && sel.includes(i);
    const draw = board(q => ({ on: sel.includes(q.id), cls: `deep ${at(q.id) !== ORIG ? "changed" : ""} ${waits(q.id) ? "pending" : ""}`, aria: `${q.full}, ${at(q.id)} millimetres${P[q.id].why ? ", stays as it is" : ""}`, fx: P[q.id].why ? "" : toggle(q.id), html: `<span>${q.l}</span><small>${at(q.id)}</small>` }), rowsOf(d));

    const wanted = v.wait || v.bad, goal = wanted ? depthOf(wanted) : null, to = goal ? goal(sel[0]) : "", left = goal ? sel.filter(i => goal(i) !== at(i)) : [], took = sel.filter(i => !left.includes(i));
    const err = (t, again) => `<div class="status-line err" role="status">${t} ${fbtn("Try again", again)}</div>`;
    const line = fv("in.cut", "") ? `<div class="status-line err" role="status">A change of several keys was cut off, so what the keyboard says of them may not be in effect. Change the keys again, or put the originals back.</div>`
      : v.wait ? fwait(to === ORIG ? `Waiting for ${d.name} to put the originals of ${these} back…` : `Waiting for ${d.name} to confirm ${to} mm for ${these}…`)
      : v.bad && fv("in.silent", "") ? err(`${d.name} did not say whether it took ${to} mm for ${these}. The numbers are what it said before.`, fto(k, v.now, v.bad))
      : v.bad ? err(`${took.length ? `${d.name} took ${to} mm for ${few(full(took))}, but not for ${few(full(left))}.` : `${d.name} did not confirm ${to} mm for ${these}.`} ${left.length === 1 ? `${full(left)[0]} is` : "They are"} still at ${few([...new Set(left.map(at))])} mm.`, fto(k, v.now, v.bad)) : "";

    const y = p => 26 + p * 22;
    const side = `<svg class="in-side" viewBox="0 0 150 120" role="img" aria-label="${one ? `These keys count as pressed after ${one} of ${TOP} millimetres` : "These keys have different depths"}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M30 26l6-16h46l6 16z" fill="var(--in-body)"/><path d="M59 26v10" opacity=".5"/><path d="M20 ${y(0)}h78M20 ${y(TOP)}h78" opacity=".35"/>
      ${one ? `<rect x="30" y="${y(0)}" width="58" height="${y(+one) - y(0)}" fill="color-mix(in srgb, var(--tone) 30%, transparent)" stroke="none"/><path d="M20 ${y(+one)}h84" stroke="var(--tone)" stroke-width="3"/><text x="110" y="${y(+one) + 4}">${one}</text>` : ""}${!one || +one > .5 ? `<text x="110" y="${y(0) + 4}" class="dim">0</text>` : ""}${!one || +one < 2.9 ? `<text x="110" y="${y(TOP) + 4}" class="dim">${TOP}</text>` : ""}</svg>`;
    const depth = fr("Counts as pressed after", !sel.length ? "Choose keys in the drawing first." : fine && one ? "Moving the slider sets an individual depth for each selected key." : one ? one === ORIG && !some ? "Not changed here." : one === ORIG ? "This is the original." : `The original is ${ORIG} mm.` : "These keys have different depths. The slider gives them all the same.", `<span class="row-value in-big">${one ? `${one} mm` : sel.length ? `${vals[0]} to ${vals.at(-1)} mm` : "—"}</span>`)
      + `<div class="in-slide"><input type="range" class="${one ? "" : "nothumb"}" min="${scale / 10}" max="${TOP * scale}" value="${one ? Math.round(one * scale) : scale / 10}" aria-label="Depth of ${these}" aria-valuetext="${one ? `${one} millimetres` : "different depths"}" data-indepth="${k}:${v.now}" ${locked ? "disabled" : ""}><span class="in-ends"><i>Light touch, 0.1 mm</i><i>All the way, ${TOP} mm</i></span></div>
        <div class="in-foot"><span>${one && +one <= .3 ? "This shallow, a resting finger can press the keys." : ""}</span><button class="btn small in-back" ${locked || !some ? "disabled" : ""} data-fx="${fto(k, v.now, put(ORIG))}">${ICO.back}Put the originals back</button></div>`;

    /* Rapid trigger of the chosen keys: one switch when they agree, two buttons when they do not. */
    const on = t => i => t.split(",").includes(i), fast = on(r.now), yes = quick.filter(fast), rk = `${d.id}.rapid`, all = o => { const s = new Set(r.now.split(",")); quick.forEach(i => o ? s.add(i) : s.delete(i)); return [...s].join(","); };
    const none = +fv("in.zero", "0") ? quick.filter(i => !FAST.includes(i)) : [], WHAT = "Also reacts when a key changes direction further down";
    const rapid = !sel.length ? "" : (r.wait ? fwait(`Waiting for ${d.name} to confirm rapid trigger of ${these}…`) : r.bad ? err(`${d.name} did not confirm rapid trigger of ${few(full(quick.filter(i => on(r.bad)(i) !== fast(i))))}. ${yes.length ? "The others have it." : "They are still without it."}`, fto(rk, r.now, r.bad)) : "")
      + (none.length ? fr("Rapid trigger", `${none.length === quick.length ? "These keys have" : `${none.length} of these keys have`} no distances for rapid trigger yet (the keyboard says 0 mm). Set both first; you can change them afterwards.${none.length === quick.length ? "" : " The others keep theirs."}`, `<button class="btn small" ${locked ? "disabled" : ""} data-fx="in.zero:0">Set both to 0.2 mm</button>`)
        : yes.length === quick.length || !yes.length ? fr("Rapid trigger", WHAT, fsw(!!yes.length, fto(rk, r.now, all(!yes.length)), "Rapid trigger", { pending: !!r.wait, disabled: locked }))
        : fr("Rapid trigger", `${WHAT}. On for ${few(full(yes))}, off for ${quick.length - yes.length <= 4 ? few(full(quick.filter(i => !fast(i)))) : `the other ${quick.length - yes.length}`}.`, `<span class="chips"><button class="btn small" ${locked ? "disabled" : ""} data-fx="${fto(rk, r.now, all(true))}">Turn on for all</button><button class="btn small" ${locked ? "disabled" : ""} data-fx="${fto(rk, r.now, all(false))}">Turn off for all</button></span>`))
      + (!none.length && yes.length === quick.length ? [["Presses again after", "How far down a key must move again", fv("in.down", "0.5")], ["Lets go after", "How far up it must move", "0.5"]].map(([t, what, x]) => { const mixed = x.includes(" to ");
        return fr(t, mixed ? `${what}. The slider gives them all the same.` : what, `<span class="row-value">${x} mm</span>`) + `<div class="in-slide" style="padding:0 16px 12px"><input type="range" class="${mixed ? "nothumb" : ""}" min="${scale / 10}" max="${scale * 2}" value="${mixed ? scale / 10 : Math.round(x * scale)}" aria-label="${these}, ${t}" ${locked ? "disabled" : ""}></div>`; }).join("") : "")
      + (odd.length ? fr("Not for every key", `${full(odd).join(", ")} ${odd.length > 1 ? "keep their" : "keeps its"} rapid trigger as it is: the keyboard says a distance Device Center does not know.`, `<button class="btn small">Check my device</button>`) : "");

    const n = new Set([...Object.keys(parse(val(d, "map").now, "~")), ...changed]).size;
    return `${banner(d)}${profile(d, c.lock)}<div class="group-title">How deep each key must go</div><div class="group">${which(ui)}<div class="in-draw">${draw}</div>
        <div class="in-legend">${changed.length ? "<i></i>" : ""}${changed.length ? `${changed.length} changed` : "Nothing is changed here"}<span>Click a key to add it or to take it out.${fine ? " The keys are in the order of a list, not as on the keyboard." : ""}</span></div></div>
      <div class="group-title">${title}</div><div class="group"><div class="in-depth">${side}<div>${depth}</div></div>${line}${rapid}</div>
      ${sel.length ? ends(d, these, yes.length === quick.length, locked) : ""}
      ${keep(d, changed.length, locked)}<div class="group-title"> </div><div class="group">${row({ title: "Put every original back…", sub: n ? `${n} key${n > 1 ? "s" : ""} changed: what they do, or how deep they go` : "Nothing is changed here", danger: !!n && !c.lock, act: n && !c.lock ? "in-map" : "" })}</div>
      <p class="footnote">${isOld(d) ? `Values from 14:29. ${offNote(d)}` : fine ? profileNote : `${raw === "all" ? "Every key but Fn, which stays as it is. " : ""}${fv("in.keep", "") && fv("in.keep", "") !== "kept" ? "The keyboard keeps this itself until it is unplugged. Then it does again what its profile has." : "The keyboard keeps this itself, in the profile in use, also on another computer."}${fv("in.keep", "") ? " As far as we know, nobody has tried to keep it in this model yet. A change counts only when the keyboard confirms it." : ""}`}</p>`;
  };

  /* ---------- What else a key can do: a page of its own, for models on which a source says what these jobs do. The second key is chosen in the drawing.
     Nothing is sent until "Use it"; taking a job off is sent at once. State: in.key the key, in.job what is open, in.pair the second key, in.jobs what the keyboard has. ---------- */
  const JOBS = { none: "Nothing more", snap: "Last key wins", hold: "Tap and hold", stay: "Stays on" };
  const TAG = { half: "other", snap: "last", hold: "hold", stay: "on", deep4: "depth" };
  /* Keyboards that know more ways than "last" (Keychron, Lemokey, Wooting) have one chip for all of them, "One of two", and below it which key counts. State: in.kinds, in.win; in.jobs then has the way, too: a=snap+d+this. */
  const WINS = { last: ["Last pressed", (a, b) => `While both are held, only the one pressed last counts. When it is let go, the other one counts again if it is still held.`, "last"],
    this: [a => `Always ${a}`, (a, b) => `While both are held, only ${a} counts. When it is let go, ${b} counts if it is still held.`, "one"],
    that: [(a, b) => `Always ${b}`, (a, b) => `While both are held, only ${b} counts. When it is let go, ${a} counts if it is still held.`, "one"],
    deep: ["The deeper one", (a, b) => `While both are held, only the one that is further down counts.`, "deep"],
    none: ["Neither", (a, b) => `While both are held, none of them counts. When one is let go, the other one counts.`, "none"] };
  const more = (d, h) => {
    const { ctx, ui, board, rowsOf, partsOf, banner, isOld, offNote, ICO } = h;
    const kinds = fv("in.kinds", "") === "1", LABEL = { half: "Half of a job", ...JOBS, ...(kinds ? { snap: "One of two" } : {}), ...(BYD.on() ? { deep4: "By depth" } : {}) }, wins = Object.keys(WINS).filter(k => k !== fv("in.without", ""));
    const byLetter = fv("in.letters", "") === "1", full = +fv("in.full", "0"), c = ctx(d), P = partsOf(d), key = fv("in.key", "a"), jobs = Object.fromEntries(fv("in.jobs", "").split(",").filter(Boolean).map(j => j.split("="))), has = jobs[key] ? jobs[key].split("+") : ["none"], open = fv("in.job", has[0]), win = fv("in.win", has[2] || "last");
    const pair = fv("in.pair", has[1] || ""), picking = !pair && fv("in.pick", "") === "1", w = fv("in.wait", ""), bad = fv("in.bad", ""), off = c.lock || !!w, name = i => byLetter ? P[i].full.replace(/.*: /, "") : P[i].full, isSet = open === has[0] && pair === (has[1] || "") && win === (has[2] || "last") && open !== "none", said = (x) => typeof x === "function" ? x(name(key), pair ? name(pair) : "the other key") : x;
    const draw = board(q => { const j = jobs[q.id], t = j ? (kinds && j.split("+")[2] ? WINS[j.split("+")[2]][2] : TAG[j.split("+")[0]]) : "", on = q.id === key || (open !== "none" && open !== "stay" && open !== "deep4" && q.id === pair);
      return { on, cls: `deep ${j ? "changed" : ""} ${w && on ? "pending" : ""}`, aria: `${q.full}${j ? `, ${LABEL[j.split("+")[0]].toLowerCase()}` : ""}${P[q.id].why ? ", stays as it is" : ""}`, fx: P[q.id].why || off ? "" : picking ? (q.id === key ? "" : ui("pair", q.id)) : ui("key", q.id), html: `<span>${q.l}</span><small>${t || "&nbsp;"}</small>` }; }, rowsOf(d));
    const chips = `<div class="in-cats"><span class="chips" role="group" aria-label="What else ${name(key)} does">${Object.entries(LABEL).filter(([id]) => id !== "half" && (!kinds || id !== "hold") && !(byLetter && id === "stay")).map(([id, l]) => `<button class="chip" aria-pressed="${open === id}" ${off ? "disabled" : ""} ${open === id ? "" : `data-fx="${ui("job", id)}"`}>${l}</button>`).join("")}</span></div>`;
    const second = (title, sub) => fr(title, sub, `<span class="chips">${pair ? `<span class="row-value">${name(pair)}</span>` : ""}<button class="btn small" ${off ? "disabled" : ""} data-fx="${pair ? ui("pair", "") : ui("pick", picking ? "" : "1")}">${picking ? "Cancel" : pair ? "Another key…" : "Choose a key…"}</button></span>`);
    const slide = (t, sub, v, max, at) => fr(t, sub, `<span class="row-value">${v}</span>`) + `<div class="in-slide" style="padding:0 16px 12px"><input type="range" min="1" max="${max}" value="${at}" aria-label="${t}" ${off ? "disabled" : ""}></div>`;
    const warn = `<div class="banner warn" role="note" style="margin:0 16px 12px">${I.warn}<span class="grow"><b>Some games forbid this.</b> It is also called Snap Tap or SOCD. Check the rules of your game before you use it there.</span></div>`;
    const body = { none: fr("Nothing more", `${name(key)} does one thing, however it is pressed.`, ""),
      snap: second("Together with", kinds ? "While both are held, not both of them count." : `While both are held, only the one pressed last counts. When it is let go, the other one counts again if it is still held.`)
        + (kinds ? fr("Which one counts", said(WINS[win][1]), "") + `<div class="in-cats" style="padding-top:0"><span class="chips" role="group" aria-label="Which one counts">${wins.map(k => `<button class="chip" aria-pressed="${win === k}" ${off ? "disabled" : ""} ${win === k ? "" : `data-fx="${ui("win", k)}"`}>${said(WINS[k][0])}</button>`).join("")}</span></div>` : "") + (byLetter ? fr("It counts by letter", `${pair ? `Every key that types ${name(key)} or ${name(pair)}` : "Every key that types one of the two letters"} belongs to the pair, on every layer.`, "") : "") + (full ? `<div class="status-line err" role="status">The keyboard has room for ${full} pairs, and all are in use. Take one off first.</div>` : "") + warn,
      hold: second("When it is only tapped", `Held, it is ${name(key)} as before. Tapped, it is this key.`) + slide("Counts as held after", "A shorter press is a tap", "200 ms", 100, 20),
      stay: fr("One press turns it on, the next one off", "Held a little longer, it works as usual and ends when you let go.", ""),
      deep4: BYD.on() ? BYD.body({ ui, name, off, key }) : "",
      half: fr("Half of a second job", `A change was cut off, and ${name(key)} has only half of a second job. ${fv("in.halfnew", "") ? fv("in.halfmac", "") ? "The saved copy is damaged in the same way, so what this key did before is not known. Give it a key on the keys page." : "The saved copy is damaged in the same way, so what this key did before is not known. Taking it off gives the key the job it had when new." : "Taking it off gives it back what it had."}`, "") }[open];
    const no4 = open === "deep4" ? BYD.foot(name, key) : "", ready = open === "stay" || (open === "deep4" && !no4) || (open !== "none" && pair), use = open === "none" || open === "half" || isSet ? "" : `<div class="in-foot" style="padding:0 16px 14px"><span>${jobs[pair] && open === "snap" ? `${name(pair)} has another job. Take that off first.` : no4 || (open === "deep4" ? BYD.note() : "")}</span><button class="btn small primary" ${ready && !off && !full && !(jobs[pair] && open === "snap") ? "" : "disabled"}>Use it</button></div>`;
    const back = has[0] === "none" || fv("in.halfmac", "") ? "" : `<div class="in-foot" style="padding:0 16px 14px"><span></span><button class="btn small in-back" ${off ? "disabled" : ""}>${ICO.back}Take it off</button></div>`;
    const what = open === "snap" && pair ? `"${LABEL[open]}" for ${name(key)} and ${name(pair)}` : `"${LABEL[open]}" for ${name(key)}`;
    const line = w ? fwait(`Waiting for ${d.name} to confirm ${what}…`) : bad ? `<div class="status-line err" role="status">${d.name} did not confirm ${what}. ${bad === "half" ? `${name(key)} took it and ${name(pair)} did not. Take it off ${name(key)}, then try again.` : `It has no second job. ${fbtn("Try again", "in.bad:::")}`}</div>` : "";
    const n = Object.keys(jobs).length;
    return `${banner(d)}<div class="group-title">What else a key can do</div><div class="group"><div class="in-draw">${draw}</div><div class="in-legend">${n ? "<i></i>" : ""}${n ? `${n} key${n > 1 ? "s have" : " has"} a second job` : "No key has a second job"}<span>${picking ? open === "deep4" ? `<b>Click the key to type.</b>` : `<b>Click the second key.</b>` : d.id === "inwooting" ? "Choose a key. They are in the order of a list, not as on the keyboard." : "Choose a key."}</span></div></div>
      <div class="group-title">${P[key].full}</div><div class="group">${open === "half" ? "" : chips}${body}${line}${isSet ? back : use || back}</div>
      <p class="footnote">${isOld(d) ? `Values from 14:29. ${offNote(d)}` : d.id === "inwooting" ? "The keyboard does this itself, in the profile in use, also on another computer. As far as we know, nobody has tried how second jobs of a key work on this model with Device Center yet. A change counts only when the keyboard confirms it." : byLetter ? "The keyboard does this itself, also on another computer. It confirms each pair. It is then asked to keep them when it is unplugged, but it does not say whether it did: look here again after it was unplugged once. As far as we know, nobody has tried this on this model yet. A change counts only when the keyboard confirms it." : "The keyboard does this itself, in the profile in use, also on another computer. A key with a second job has no other changes on the pages about keys and depth until you take the job off. As far as we know, nobody has tried how second jobs of a key work on this model yet. A change counts only when the keyboard confirms it."}</p>`;
  };
  const moreScenes = (sc, F6) => { const s = f => sc(f["in.own"] === "1" ? "inwooting" : F6, f, { sub: "in-more" });
    return { ...BYD.scenes(s), "Mice and keyboards: what else a key can do": {
      "in-more": ["Nothing yet", s({})],
      "in-more-snap": ["Last key wins: no second key yet", s({ "in.job": "snap" })],
      "in-more-snap-pick": ["Last key wins: the second key is chosen in the drawing", s({ "in.job": "snap", "in.pick": "1" })],
      "in-more-snap-ready": ["Last key wins: ready to be used", s({ "in.job": "snap", "in.pair": "d" })],
      "in-more-snap-taken": ["Last key wins: the second key has another job", s({ "in.job": "snap", "in.pair": "d", "in.jobs": "d=stay" })],
      "in-more-snap-wait": ["Last key wins: waiting", s({ "in.job": "snap", "in.pair": "d", "in.wait": "1" })],
      "in-more-snap-failed": ["Last key wins: not confirmed", s({ "in.job": "snap", "in.pair": "d", "in.bad": "all" })],
      "in-more-snap-half": ["Last key wins: only one of the two took it", s({ "in.jobs": "a=snap+d", "in.bad": "half" })],
      "in-more-half": ["A change that was cut off left half of a job", s({ "in.jobs": "a=half" })],
      "in-more-half-new": ["Half of a job that the saved copy has, too", s({ "in.jobs": "a=half", "in.halfnew": "1" })],
      "in-more-half-mac": ["Half of a job on the keys for a Mac, which the saved copy has too", s({ "in.jobs": "a=half", "in.halfnew": "1", "in.halfmac": "1" })],
      "in-more-snap-set": ["Last key wins: in use", s({ "in.jobs": "a=snap+d,d=snap+a" })],
      "in-more-two": ["One of two: no second key yet", s({ "in.kinds": "1", "in.job": "snap" })],
      "in-more-two-ready": ["One of two: the deeper one, ready to be used", s({ "in.kinds": "1", "in.job": "snap", "in.pair": "d", "in.win": "deep" })],
      "in-more-two-set": ["One of two: always one of them, in use", s({ "in.kinds": "1", "in.jobs": "a=snap+d+this,d=snap+a+that,w=stay" })],
      "in-more-two-failed": ["One of two: not confirmed", s({ "in.kinds": "1", "in.job": "snap", "in.pair": "d", "in.win": "none", "in.bad": "all" })],
      "in-more-hold": ["Tap and hold", s({ "in.key": "caps", "in.job": "hold", "in.pair": "esc" })],
      "in-more-stay": ["Stays on", s({ "in.key": "w", "in.job": "stay" })],
      "in-more-several": ["Several in use", s({ "in.key": "caps", "in.jobs": "a=snap+d,d=snap+a,caps=hold+esc,w=stay" })],
      "in-more-unplugged": ["Unplugged", s({ "in.jobs": "a=snap+d,d=snap+a", "in.state": "unplugged" })] } }; };

  const scenes = (sc, F6) => {
    const now = "w=0.4,a=0.4,s=0.4,d=0.4", to = "w=0.8,a=0.8,s=0.8,d=0.8", s = (sel, f) => sc(F6, { "in.sel": sel, ...f }, { sub: "in-depth" }), D = F6 + ".depth", R = F6 + ".rapid";
    return { "Mice and keyboards: depth of several keys": {
      "in-depth-several": ["W A S D", s(WASD)],
      "in-depth-several-own": ["Keys of one's own choice", s("q,w,e,a,s,d", { [D]: now + ",q=0.4,e=0.4" })],
      "in-depth-several-all": ["All keys, different depths", s("all")],
      "in-depth-several-none": ["No key is chosen", s("none")],
      "in-depth-several-wait": ["Waiting", s(WASD, { [D]: `${now}>${to}` })],
      "in-depth-several-some": ["One key did not take it", s(WASD, { [D]: `w=0.8,a=0.8,s=0.8,d=0.4!${to}` })],
      "in-depth-several-failed": ["No key took it", s(WASD, { [D]: `${now}!${to}` })],
      "in-depth-several-silent": ["The keyboard did not answer", s(WASD, { [D]: `${now}!${to}`, "in.silent": "1" })],
      "in-depth-several-cut": ["After a pulled cable or a crash in the middle of a change", s(WASD, { "in.cut": "1" })],
      "in-depth-several-back": ["The originals are on their way back", s(WASD, { [D]: `${now}>-` })],
      "in-depth-several-rapid-wait": ["Rapid trigger waiting", s("all", { [R]: `${WASD}>${WASD},q` })],
      "in-depth-several-rapid-some": ["Rapid trigger: one key did not take it", s("q,w,e,a,s,d", { [R]: `${WASD},q!${WASD},q,e` })],
      "in-depth-several-zero": ["Rapid trigger: some keys have no distances yet", s("all", { "in.zero": "1" })],
      "in-depth-several-odd": ["Rapid trigger: a key with a distance nobody knows", s("w,a,s,d,enter", { "in.odd": "enter" })],
      "in-depth-several-mixed": ["Rapid trigger: different distances", s(WASD, { "in.down": "0.2 to 0.5" })],
      "in-depth-several-ends": ["Dead zone at the bottom: different values", s("q,w,e", { "in.ends": "1", "in.bottom": "0.3 to 0.5", [R]: "a" })],
      "in-depth-several-unplugged": ["Unplugged", s(WASD, { "in.state": "unplugged" })] } };
  };
  const keepScenes = sc => { const HV = "inhunts60", D = HV + ".depth", now = "w=0.4,a=0.4,s=0.4,d=0.4", s = (keep, f) => sc(HV, { "in.sel": WASD, [D]: now, "in.keep": keep, ...f }, { sub: "in-depth" });
    return { "Mice and keyboards: a change stays in the keyboard": {
      "in-keep": ["Changed, and gone when it is unplugged", s("lost")],
      "in-keep-none": ["Nothing to keep", s("none", { [D]: "-" })],
      "in-keep-wait": ["Waiting", s("wait")],
      "in-keep-done": ["Kept", s("kept")],
      "in-keep-failed": ["Not confirmed", s("failed")] } }; };

  /* ---------- An Apex Pro with firmware 4.16.8: a second press further down, and a guard against slips. Below the key on the page of one key.
     State: in.second the depth of the second press ("" is the bottom), in.slip on or off, in.slipms the time; in.deeper what waits or failed. ---------- */
  const APEX = "inapexpro";
  const deeper = (d, key, one, name, off, h) => { if (d.id !== APEX) return "";
    const at = fv("in.second", ""), slip = fv("in.slip", "") === "on", ms = fv("in.slipms", "500"), w = fv("in.deeper", ""), lock = off || w.endsWith("-wait");
    const slide = (t, val, min, max, v, a, b) => `<div class="in-slide" style="padding:0 16px 12px"><input type="range" min="${min}" max="${max}" value="${v}" aria-label="${name}, ${t}" aria-valuetext="${val}" ${lock ? "disabled" : ""}><span class="in-ends"><i>${a}</i><i>${b}</i></span></div>`;
    const wait = (k, t) => w === `${k}-wait` ? fwait(`Waiting for ${d.name} to confirm ${t}…`) : w === `${k}-failed` ? ferr(`${d.name} did not confirm ${t}. It still has what is shown here.`, "in.deeper:") : "";
    return `<div class="group-title">${name}, pressed further down</div><div class="group">
        ${fr("A second press starts after", at ? "The original is the very bottom." : "Not changed here. Always deeper than the first press.", `<span class="row-value">${at ? `${at} mm` : "The very bottom"}</span>`)}${slide("second press", at ? `${at} millimetres` : "the very bottom", Math.round(one * 10) + 1, 40, at ? Math.round(at * 10) : 40, `Just after the first, ${(+one + .1).toFixed(1)} mm`, "The very bottom")}${wait("second", `the second press of ${name}`)}
        ${row({ title: "What the second press does", sub: fv("in.seconddoes", "") || "As it came with the keyboard", link: true, go: "sub:in-map" })}</div>
      <div class="group-title">Guard against slips</div><div class="group">
        ${fr(`Guard ${name}`, `For a moment after a key next to it was pressed, ${name} must go deeper to count`, fsw(slip, "in.slip:" + (slip ? "off" : "on"), `Guard ${name}`, { pending: w === "slip-wait", disabled: lock }))}${wait("slip", `the guard of ${name}`)}
        ${slip ? fr("How much deeper", "", `<span class="row-value">2.0 mm</span>`) + slide("how much deeper", "2.0 millimetres", 1, 40, 20, "0.1 mm", "4.0 mm") : ""}
        ${fr("For how long", "For every key with a guard. It ends earlier when the first key is let go.", `<span class="row-value">${ms} ms</span>`)}${slide("for how long", `${ms} milliseconds`, 1, 20, ms / 50, "50 ms", "1000 ms")}</div>`; };
  const deeperScenes = sc => { const s = (f, o) => sc(APEX, { "in.key": "s", ...f }, { sub: "in-depth", ...o });
    return { "Mice and keyboards: a second press and a guard against slips": {
      "in-deeper": ["As the keyboard came", s({})],
      "in-deeper-set": ["Both in use", s({ "in.second": "3.0", "in.seconddoes": "E", "in.slip": "on" })],
      "in-deeper-wait": ["The second press is waiting", s({ "in.second": "3.0", "in.seconddoes": "E", "in.deeper": "second-wait" })],
      "in-deeper-failed": ["The guard was not confirmed", s({ "in.deeper": "slip-failed" })],
      "in-deeper-keys": ["What the second press does", s({ "in.layer": "2", "in.key": "s", [APEX + ".map"]: "s=E" }, { sub: "in-map" })],
      "in-deeper-unplugged": ["Unplugged", s({ "in.second": "3.0", "in.slip": "on", "in.state": "unplugged" })] } }; };
  return { page, profile, profileNote, more, ends, which, chosen, deeper, scenes: (sc, F6) => ({ ...scenes(sc, F6), ...moreScenes(sc, F6), ...keepScenes(sc), ...deeperScenes(sc) }) };
})();
