/* Keys of a VIA keyboard that lead to another layer, and keys that are something else while held; and for a Keychron keyboard all keys at once and "One of two".
   Loaded before inputs.js, whose rows and page it is given. Only with in.lay, so every approved scene is as before. Values are made up. Notes: NOTES.md, "Layer keys, tap and hold".
   State: in.layer, in.taken the layers on which the chosen key does something of its own. */
const LAY = (() => {
  const ID = "laykey", TOP = 4, BELOW = "Same as the layer below", MODS = ["Left Ctrl", "Left Shift", "Left Alt", "Left Win"], CUT = { "Left Ctrl": "Ctrl", "Left Shift": "Shift", "Left Alt": "Alt", "Left Win": "Win" };
  const devices = { [ID]: { name: "Keychron V3 Max", kind: "keyboard", by: "cable", tone: "#5b8def", noBattery: "The battery can't be read by cable.", layers: TOP, nkey: true, zones: {}, effects: [], speeds: 0, vals: { map: "-", nkro: "on" } } };
  const on = d => !!d && fv("in.lay", "") === "1", at = () => +fv("in.layer", "1"), taken = () => fv("in.taken", "").split(",").filter(Boolean).map(Number).filter(l => l > at());
  const held = l => `Layer ${l} while held`, flip = l => `Layer ${l} on and off`, isFlip = t => t.endsWith(" on and off"), when = (tap, h) => `${tap}, ${h} when held`;
  const tapOf = t => t.endsWith(" when held") ? t.slice(0, t.indexOf(", ")) : t;
  /* What the drawing says on a key. */
  const short = t => { const m = /^Layer (\d) (.*)$/.exec(t); if (m) return m[2] === "while held" ? `L${m[1]}` : `L${m[1]} on`;
    if (t === BELOW) return "▽"; if (!t.endsWith(" when held")) return null; const h = t.slice(t.indexOf(", ") + 2, -10); return `${tapOf(t)} ${CUT[h] || "L" + h.slice(-1)}`; };
  /* A key that led to another layer before the first change can be changed, and the page says what that costs. A key that leads to a layer from layer 1 stays "same as below" above it. */
  const part = (d, k, map) => { const l = at(), does = map[k.id];
    if (l > 1) { const leads = does && /Layer (\d)/.exec(does); return { full: k.full.replace(/: .*/, ""), orig: BELOW, why: leads ? `on layer 1 this key leads to layer ${leads[1]}. It must be the same as there, so that there is always a way back` : null }; }
    return k.id === "k30" ? { full: "Row 3, column 7", orig: held(2), why: null } : { full: k.full, orig: k.l, why: null }; };
  /* Held, a layer needs only its own place to be free (`no`); on and off, all above. */
  const chips = (label, all, now, want, set, off, no = []) => `<div class="f-pick" style="padding-top:0"><span class="chips" role="group" aria-label="${label}">${all.map(([t, l]) => `<button class="chip ${want === t && t !== now ? "pending" : ""}" aria-pressed="${t === now}" ${t === now ? "" : `data-fx="${set(t)}"`} ${off || no.some(n => t.includes(`Layer ${n}`)) ? "disabled" : ""}>${l}</button>`).join("")}</span></div>`;
  const list = a => a.length < 2 ? a.join("") : `${a.slice(0, -1).join(", ")} and ${a.at(-1)}`;
  const some = t => `layer${t.length > 1 ? "s" : ""} ${list(t)}`, busy = t => `On ${some(t)} this key does something of its own, so it could not bring you back from there. Choose "${BELOW}" for it on ${some(t)} first.`;
  const above = () => Array.from({ length: TOP - at() }, (_, i) => at() + 1 + i);
  const body = (cat, now, want, set, off) => { const t = taken(), l = at(), no = off || !!t.length, up = above();
    if (cat === "layer") return (l > 1 ? fr(BELOW, "This layer changes nothing for this key.", "") + chips(BELOW, [[BELOW, BELOW]], now, want, set, off) : "")
      + (up.length ? (t.length ? `<div class="status-line err" role="status">${busy(t)}</div>` : "")
        + fr("Another layer while it is held", "Meanwhile the other keys do what they have on that layer. Let go, and all is as before.", "") + chips("Another layer while it is held", up.map(n => [held(n), `Layer ${n}`]), now, want, set, off, t) : "")
      + (l > 1 ? fr("A layer on and off", "Only a key of layer 1 can do this: from there the same key always brings you back.", "")
        : fr("A layer on and off", "One press turns the layer on, the next one off again. The key is the same on every layer, so there is always a way back. A keyboard that was unplugged or switched off starts with the layer off, too.", "") + chips("A layer on and off", up.map(n => [flip(n), `Layer ${n}`]), now, want, set, no));
    const tap = tapOf(now), plain = !/^(Layer|Same|Does|Makes|Mute|Volume|Play|Next|Previous|Stop)|^(Left|Right) (Ctrl|Shift|Alt|Win)$/.test(tap);
    if (!plain) return fr("Choose a key for tapping first", "Under Special keys, Letters, digits or F keys. Then it can be something else while it is held.", "");
    return fr("Tapped", `It goes on typing ${tap}. To type something else, choose that key first and come back here.`, `<span class="row-value">${tap}</span>`)
      + fr("Held, it is", "The keyboard decides how long a tap is: as a rule a fifth of a second. On a key you type with, a slow press can then count as held.", "") + chips("Held, it is", MODS.map(m => [when(tap, m), m]), now, want, set, off)
      + (up.length ? (t.length ? `<div class="status-line err" role="status">${busy(t)}</div>` : "") + chips("Held, another layer", up.map(n => [when(tap, `Layer ${n}`), `Layer ${n}`]), now, want, set, off, t) : ""); };
  /* Which layer is on cannot be read, so this is said before such a key is changed. */
  const lead = (now, was) => { const m = now === was && /Layer (\d)/.exec(now); return m ? `<div class="banner info" role="note" style="margin:0 16px 12px">${I.info}<span class="grow"><b>This key leads to layer ${m[1]}.</b> If no other key does, you can't get there after a change. “Put the original back” brings it again.</span></div>` : ""; };
  const note = (now, was) => lead(now, was) + (isFlip(now) ? `<div class="banner info" role="note" style="margin:0 16px 12px">${I.info}<span class="grow"><b>Turn ${now.replace(" on and off", "").toLowerCase()} off before you change this key.</b> Device Center can't see whether it is on. If it stays on, switch the keyboard off or unplug it once.</span></div>` : "");
  /* Up to three keys at once, as Ctrl + Shift + Escape. Nothing is sent before "Use it". State: in.held the keys that are held, in.with the last one, in.withcat where it is chosen. */
  const more = () => fv("in.several", "") === "1", HELD = { "Left Ctrl": "Ctrl", "Left Shift": "Shift", "Left Alt": "Alt", "Left Win": "Win" };
  const several = (now, want, set, off, { ui, LISTS }) => { const m = now.includes(" + ") ? now.split(" + ") : [], kept = fv("in.held", m.slice(0, -1).join(",")).split(",").filter(Boolean), key = fv("in.with", m.at(-1) || ""), cat = fv("in.withcat", "letters"), most = 2;
    const flipKey = h => (kept.includes(h) ? kept.filter(x => x !== h) : Object.values(HELD).filter(x => x === h || kept.includes(x))).join(","), all = [...kept, key].filter(Boolean).join(" + "), ready = kept.length && key;
    const pick = (label, items, sel, k, small) => `<div class="f-pick" style="padding-top:0"><span class="chips ${small ? "in-small" : ""}" role="group" aria-label="${label}">${items.map(([id, l, to, no]) => `<button class="chip" aria-pressed="${sel(id)}" ${off || no ? "disabled" : ""} data-fx="${ui(k, to)}">${l}</button>`).join("")}</span></div>`;
    return fr("Held", "One or two of these. They are the left ones.", "") + pick("Held", Object.values(HELD).map(h => [h, h, flipKey(h), !kept.includes(h) && kept.length >= most]), h => kept.includes(h), "held")
      + fr("Together with", "", "") + `<div class="in-cats" style="padding-top:0"><span class="seg g wrap" role="group" aria-label="Together with">${["letters", "keys", "fkeys"].map(q => `<button class="${q === cat ? "on" : ""}" aria-pressed="${q === cat}" ${q === cat ? "" : `data-fx="${ui("withcat", q)}"`}>${LISTS[q][0]}</button>`).join("")}</span></div>`
      + pick("Together with", LISTS[cat][1].filter(t => !/^(Left|Right) (Ctrl|Shift|Alt|Win)$/.test(t)).map(t => [t, t, t]), t => t === key, "with", cat !== "keys")
      + `<div class="in-foot" style="padding:0 16px 14px"><span>${ready ? all === now ? `${all}: in use.` : `The key will type ${all}.` : "Choose what is held, and one more key."}</span><button class="btn small primary" ${ready && !off && all !== now ? `data-fx="${set(all)}"` : "disabled"}>Use it</button></div>`; };
  const brief = t => t.includes(" + ") ? "+" + ({ Escape: "Esc", Delete: "Del" }[t.split(" + ").at(-1)] || t.split(" + ").at(-1)) : t.endsWith(" click") && more() ? t.slice(0, -6) : null;
  const NEW = () => more() ? " As far as we know, nobody has tried several keys at once or a mouse button on a key of this model yet. A change counts only when the keyboard confirms it." : "";
  const FOOT = " As far as we know, nobody has tried layer keys or tap and hold on this model yet. A change counts only when the keyboard confirms that it has stored it.";
  const nkey = (x, kr) => !x.nkey ? [] : kr({ type: "switch", key: "nkro", title: "All keys at once", sub: "Also called N-key rollover. Every key you hold counts, not only six. Switch it off if a computer or its start menu does not take the keyboard.", value: x.vals.nkro,
    ...(fv("in.nkfix", "") ? { readOnly: "The keyboard says that it decides this itself, so it can only be read here." } : {}) });
  const scenes = sc => { const HB = "invia", s = (f, dev = HB) => sc(dev, { "in.lay": "1", [dev + ".map"]: "-", "in.key": "k10", ...f }, { sub: "in-map" }), m = "k10=", sev = f => sc("inkeys60", { "in.several": "1", "in.key": "caps", "in.cat": "several", "inkeys60.map": "-", ...f }, { sub: "in-map" });
    return { "Mice and keyboards: layer keys, tap and hold": {
      "in-layer": ["Layers: nothing chosen yet", s({ "in.cat": "layer" })],
      "in-layer-wait": ["Layers: waiting", s({ "in.cat": "layer", [HB + ".map"]: `->${m}Layer 2 while held` })],
      "in-layer-on": ["A layer on and off, in use", s({ "in.cat": "layer", [HB + ".map"]: `${m}Layer 2 on and off` })],
      "in-layer-taken": ["No way back on another layer: not offered", s({ "in.cat": "layer", "in.taken": "2,3" })],
      "in-layer-above": ["Layer 2: a key", s({ "in.cat": "layer", "in.layer": "2" })],
      "in-layer-way-back": ["Layer 2: the way back stays", s({ "in.layer": "2", [HB + ".map"]: `${m}Layer 2 on and off` })],
      "in-layer-fn": ["A key that led to a layer before the first change", s({ "in.key": "k30", "in.cat": "layer" })],
      "in-hold": ["Tap and hold", s({ "in.cat": "hold" })],
      "in-hold-on": ["Tap and hold, in use", s({ "in.cat": "hold", [HB + ".map"]: `${m}A, Left Ctrl when held` })],
      "in-hold-failed": ["Tap and hold: not confirmed", s({ "in.cat": "hold", [HB + ".map"]: `-!${m}A, Left Ctrl when held` })],
      "in-hold-none": ["Tap and hold: a key that types nothing", s({ "in.cat": "hold", [HB + ".map"]: `${m}Mute` })] },
    "Mice and keyboards: several keys at once": {
      "in-several": ["Nothing chosen yet", sev({})],
      "in-several-ready": ["Ready to be used", sev({ "in.held": "Ctrl,Shift", "in.with": "Escape", "in.withcat": "keys" })],
      "in-several-set": ["In use", sev({ "inkeys60.map": "caps=Ctrl + Shift + Escape", "in.withcat": "keys" })],
      "in-several-failed": ["Not confirmed", sev({ "inkeys60.map": "-!caps=Ctrl + C", "in.held": "Ctrl", "in.with": "C" })],
      "in-several-mouse": ["A key as a mouse button", sev({ "in.cat": "mouse", "inkeys60.map": "caps=Middle click" })] },
    "Mice and keyboards: more for a Keychron keyboard": {
      "in-nkey": ["All keys at once", sc(ID, {})], "in-nkey-wait": ["Waiting", sc(ID, { [ID + ".nkro"]: "on>off" })], "in-nkey-failed": ["Not confirmed", sc(ID, { [ID + ".nkro"]: "on!off" })], "in-nkey-read": ["The keyboard decides it", sc(ID, { "in.nkfix": "1" })],
      "in-snap-click": ["One of two: ready to be used", sc(ID, { "in.kinds": "1", "in.letters": "1", "in.without": "deep", "in.key": "k10", "in.job": "snap", "in.pair": "k12" }, { sub: "in-more" })],
      "in-snap-click-set": ["One of two, in use", sc(ID, { "in.kinds": "1", "in.letters": "1", "in.without": "deep", "in.key": "k10", "in.jobs": "k10=snap+k12+last,k12=snap+k10+last" }, { sub: "in-more" })],
      "in-snap-click-full": ["No room for another pair", sc(ID, { "in.kinds": "1", "in.letters": "1", "in.without": "deep", "in.key": "k10", "in.job": "snap", "in.pair": "k12", "in.full": "20" }, { sub: "in-more" })] } }; };
  return { devices, BELOW, on, NEW, more, several, brief, short, part, body, note, nkey, scenes, FOOT, ID };
})();
