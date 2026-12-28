/* Batteries: the page and the tray list of every wireless device (gap G151). Loaded before the main script of
   index.html, which calls it only while a scene of this file is open, so every approved scene is as before. The app's own devices keep
   their approved card in the tray; the others are listed under them.
   Names and values are made up. What each state says is dc-api's (dc_api::peripherals): a percentage, or the word the device
   gives, or a reason; never a percentage made from a word, and never 0% for an unknown level.
   A battery here: { pct } or { level: "critical|low|normal|high|full" } or { why }, with charging, and old: "14:29" when stale. */
const BATT = (() => {
  const S16 = p => `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${p}</svg>`;
  const ICON = {
    mouse: S16('<rect x="4" y="1.8" width="8" height="12.4" rx="4"/><path d="M8 4.4v2.2"/>'),
    keyboard: S16('<rect x="1.5" y="4" width="13" height="8.2" rx="1.6"/><path d="M4 6.8h.1M6.7 6.8h.1M9.3 6.8h.1M12 6.8h.1M5.5 9.7h5"/>'),
    controller: S16('<path d="M5 4.5h6a3.4 3.4 0 0 1 3.3 2.8l.5 3a1.7 1.7 0 0 1-3 1.3L10.6 10H5.4l-1.2 1.6a1.7 1.7 0 0 1-3-1.3l.5-3A3.4 3.4 0 0 1 5 4.5z"/><path d="M5.6 6.3v1.8M4.7 7.2h1.8M10.6 7.2h.1"/>'),
    headset: S16('<path d="M2.8 9.5V8a5.2 5.2 0 0 1 10.4 0v1.5"/><rect x="1.8" y="8.6" width="2.8" height="4.4" rx="1.3"/><rect x="11.4" y="8.6" width="2.8" height="4.4" rx="1.3"/>'),
    earbuds: S16('<path d="M5.2 3a2.3 2.3 0 0 0-2.3 2.3c0 1.3.9 2.1 1.9 2.3V12M10.8 3a2.3 2.3 0 0 1 2.3 2.3c0 1.3-.9 2.1-1.9 2.3V12"/>'),
    stylus: S16('<path d="M10.8 2.4l2.8 2.8-7.8 7.8-3.6.8.8-3.6z"/>')
  };
  const KIND = { mouse: "Mouse", keyboard: "Keyboard", controller: "Game controller", headset: "Headset", earbuds: "Earbuds", headphones: "Headphones", stylus: "Stylus" };
  const WORD = { critical: "Critical", low: "Low", normal: "Normal", high: "High", full: "Full" };
  const one = b => [b];
  /* The parts are the demo device's of index.html (D.buds), so the sidebar and the page say the same. */
  const buds = { name: "Commute Buds", kind: "earbuds", own: true, fresh: "live", get parts() { return D.buds.parts.map(p => p.pct == null ? { part: p.label, why: "not reported" } : { part: p.label, pct: p.pct, charging: p.charging }); } };
  const cans = { name: "Studio Cans", kind: "headphones", own: true, fresh: "live", parts: one({ pct: 72 }) };
  const mouse = { name: "Desk Mouse", kind: "mouse", fresh: "read", parts: one({ pct: 62 }) };
  const keys = { name: "Desk Keyboard", kind: "keyboard", fresh: "read", parts: one({ level: "normal" }) };
  const pad = { name: "Sofa Controller", kind: "controller", fresh: "read", parts: one({ pct: 35, charging: true }) };
  const game = { name: "Game Headset", kind: "headset", fresh: "read", dongle: true, parts: one({ pct: 90 }) };
  const pen = { name: "Drawing Pen", kind: "stylus", fresh: "read", parts: one({ why: "not reported" }) };
  const gone = d => ({ ...d, fresh: "gone", parts: d.parts.map(p => p.why ? { ...p, why: "not connected" } : { ...p, charging: false, old: "14:29" }) });
  /* The system stopped answering: whether the device is still there is not known, so it is not called "not connected". */
  const lost = d => ({ ...gone(d), fresh: "lost" });
  const ALL = [cans, buds, mouse, keys, pad, game];
  const SERVICE = {
    partly: ["info", "Some Bluetooth devices may be missing here.", "The system's battery service (UPower) is not running."],
    missing: ["warn", "The batteries of other wireless devices cannot be read.", "The system's battery service (UPower) is not installed or not running."],
    silent: ["warn", "The batteries of other wireless devices are not current.", "The system's battery service (UPower) did not answer."],
    os: ["info", "Only headphones, earbuds and game controllers are listed.", "The batteries of other wireless devices are not available on this system yet, only on Linux."]
  };
  const STATES = {
    "bat": ["Normal, one charging", { list: ALL }],
    "bat-low": ["Low: a percentage and a word", { list: [cans, buds, { ...mouse, parts: one({ pct: 9 }) }, { ...keys, parts: one({ level: "low" }) }, pad, game] }],
    "bat-coarse": ["Every word a device can give", { list: Object.keys(WORD).map((level, i) => ({ ...(i % 2 ? keys : mouse), name: ["Travel Mouse", "Den Keyboard", "Desk Mouse", "Desk Keyboard", "Spare Mouse"][i], parts: one({ level, charging: i === 2 }) })) }],
    "bat-unknown": ["Level not known", { list: [cans, buds, pen, { ...keys, parts: one({ why: "not reported" }) }] }],
    "bat-stale": ["Devices that went away", { list: [cans, mouse, gone(keys), gone({ ...pad, parts: one({ pct: 35 }) }), gone(pen)] }],
    "bat-many": ["More than five other devices", { list: [cans, mouse, keys, pad, game, pen, { ...mouse, name: "Travel Mouse", parts: one({ pct: 12 }) }, { ...keys, name: "Den Keyboard", parts: one({ level: "high" }) }] }],
    "bat-reading": ["First read in flight", { list: [cans, buds], reading: true }],
    "bat-none": ["No devices", { list: [] }],
    "bat-partly": ["No battery service: the kernel's list only", { list: [cans, buds, mouse, keys], service: "partly" }],
    "bat-missing": ["No battery service and no list", { list: [cans, buds], service: "missing" }],
    "bat-missing-none": ["No battery service and no devices", { list: [], service: "missing" }],
    "bat-silent": ["Battery service does not answer", { list: [cans, buds, lost(mouse), lost(keys)], service: "silent" }],
    "bat-inputs": ["Mice and keyboards with their pages (proposed): inputs.js", { get list() { return [cans, buds, ...INP.battery()]; } }],
    "bat-os": ["Windows and macOS: not available yet", { list: [cans, buds], service: "os" }]
  };
  const state = () => STATES[S.f.bat][1];
  const on = () => FX() && S.f && S.f.bat in STATES;
  const isUp = d => d.fresh === "live" || d.fresh === "read";
  const isLow = p => !p.old && !p.charging && (p.pct != null ? p.pct <= 15 : p.level === "low" || p.level === "critical");
  /* One battery at the right of a row. The bar is only for a percentage: a word has none. */
  const value = (p, label) => {
    const lab = label && p.part ? `<span class="bt-part">${p.part}</span>` : "";
    const say = `${p.part ? p.part + " battery" : "Battery"} `;
    if (p.why) return `<span class="bt-v none" role="img" aria-label="${say}${p.why}" title="${say}${p.why}">${lab}<b>—</b></span>`;
    const text = p.pct != null ? p.pct + "%" : WORD[p.level];
    const cls = `${p.old ? "old" : isLow(p) ? "low" : p.pct != null && p.pct <= 30 && !p.charging ? "mid" : ""}`;
    const bar = p.pct != null ? `<span class="mb-bar"><b class="${cls}" style="width:${p.pct}%"></b></span>` : "";
    const tip = `${say}${p.pct != null ? text : text.toLowerCase() + "; the device gives no percentage"}${p.charging ? ", charging" : ""}${p.old ? ", from " + p.old : ""}`;
    return `<span class="bt-v ${cls}" role="img" aria-label="${tip}" title="${tip}">${lab}${p.charging ? `<span class="bt-bolt">${I.bolt}</span>` : ""}${bar}<b>${text}</b></span>`;
  };
  const icon = d => ICON[d.kind === "headphones" ? "headset" : d.kind];
  const sub = d => {
    const p = d.parts[0], bits = [KIND[d.kind] + (d.dongle ? " · USB dongle" : d.usb ? " · USB" : "")];
    if (d.fresh === "lost") bits.push("values from 14:29");
    else if (d.fresh === "gone") bits.push(`not connected · ${d.parts.some(x => x.old) ? "values from 14:29" : "last seen 14:29"}`);
    else if (d.parts.length === 1 && p.why) bits.push(d.usb ? p.why : "battery level not reported");
    else bits.push(d.fresh === "live" ? "live" : "read 1 min ago", ...(d.parts.some(x => x.charging) ? ["charging"] : []), ...d.parts.filter(x => x.why).map(x => x.part.toLowerCase() + " " + x.why));
    return bits.join(" · ");
  };
  /* The app's own devices and a headset on a dongle have a page, so their rows and lines are links (the headset: approved 2026-12-22 by the
     coordinator, under the owner's delegation, G152). */
  const hasPage = d => d.own || d.dongle || d.page;
  const rowOf = d => `<div class="row ${hasPage(d) ? "link" : ""} ${!isUp(d) ? "bt-gone" : ""}" ${hasPage(d) ? 'role="button" tabindex="0"' : ""} ${d.page ? `data-dev="${d.page}"` : ""}>
    <span class="row-icon" style="--c:${!isUp(d) ? "var(--text-2a)" : d.parts.some(isLow) ? "var(--red)" : "var(--accent)"}">${icon(d)}</span>
    <span class="row-main"><span class="row-title">${d.name}</span><span class="row-sub">${sub(d)}</span></span>
    <span class="bt-vs">${d.parts.map(p => value(p, d.parts.length > 1)).join("")}</span>${hasPage(d) ? I.chev : '<span class="bt-nochev"></span>'}</div>`;
  const group = (title, list, more) => list.length || more ? `<div class="group-title">${title}</div><div class="group">${list.map(rowOf).join("")}${more || ""}</div>` : "";
  const banner = st => { if (!st.service) return ""; const [k, b, t] = SERVICE[st.service]; return `<div class="banner ${k}">${k === "warn" ? I.warn : I.info}<span class="grow"><b>${b}</b> ${t}</span></div>`; };
  const low = st => st.list.filter(d => d.parts.some(isLow)).length;
  const nav = () => { const n = low(state()); return `<button class="nav-item nav-home ${S.view === "batteries" ? "active" : ""}" data-go="batteries" title="Batteries" aria-label="Batteries${n ? ", " + n + " low" : ""}"><span class="nav-chip">${I.battery}</span><span class="nav-text"><span class="nav-name">Batteries</span></span>${n ? `<span class="nav-badge" title="Low">${n}</span>` : ""}</button>`; };
  const page = () => {
    const st = state(), up = st.list.filter(d => isUp(d)), off = st.list.filter(d => d.fresh === "gone"), old = st.list.filter(d => d.fresh === "lost"), n = low(st);
    const head = [up.length ? `${up.length} connected` : "", n ? `${n} low` : "", off.length ? `${off.length} not connected` : ""].filter(Boolean).join(" · ");
    const wait = st.reading ? `<div class="row reading" aria-busy="true"><span class="row-icon" style="--c:var(--accent)">${I.battery}</span><span class="row-main"><span class="row-title">Looking for other devices…</span><span class="row-sub">${sk(150, 10, 5)}${vh("Not read yet")}</span></span></div>` : "";
    return `<div class="home-head"><h1>Batteries</h1>${head ? `<p>${head}</p>` : ""}</div>${banner(st)}
      ${!st.list.length ? `<div class="group" style="margin-top:22px"><div class="empty"><div class="ico">${I.battery}</div><h2>No wireless devices</h2><p>${st.service ? "Headphones and earbuds appear here once they are paired." : "Headphones, mice, keyboards and game controllers appear here when they are connected."}</p><div class="flow-actions"><button class="btn primary" data-go="add">Add headphones or earbuds</button></div></div></div>` : ""}
      ${group("Headphones and earbuds", up.filter(d => d.own))}${group("Other devices", up.filter(d => !d.own), wait)}${group("Last known", old)}${group("Not connected", off)}`;
  };
  /* The app's own devices of this state, for the sidebar and the tray. */
  const ids = () => INP.on() ? ["xm4", "buds", ...INP.ids()] : state().list.flatMap(d => d === cans ? ["xm4"] : d === buds ? ["buds"] : []);
  /* In the tray, between the app's own devices and the foot: the others that are connected, the low ones first, five at most. */
  const tray = () => {
    const st = state(), others = st.list.filter(d => !d.own && isUp(d)).sort((a, b) => b.parts.some(isLow) - a.parts.some(isLow));
    const line = d => `<div class="bt-line" ${hasPage(d) ? 'role="button" tabindex="0" style="cursor:pointer"' : ""}><span class="bt-ico">${icon(d)}</span><span class="bt-name">${d.name}</span>${d.parts.map(p => value(p)).join("")}</div>`;
    const trouble = { missing: "Other batteries cannot be read", silent: "Other batteries are not current" }[st.service];
    const note = trouble ? `<div class="bt-note">${I.warn}${trouble}</div>` : st.reading ? `<div class="bt-note">Looking for other devices…</div>` : "";
    const shown = others.slice(0, 5), more = others.length - shown.length;
    return !others.length && !note ? "" : `<div class="bt-rule"></div><div class="bt-head">Other devices<button>All batteries</button></div>${shown.map(line).join("")}${more > 0 ? `<button class="bt-more">${more} more</button>` : ""}${note}`;
  };
  /* The text menu, which is what Linux trays show (approved by the coordinator 2026-12-22): a greyed-out heading, one line per
     device, then "All batteries"; a line opens the page too, a headset's its own page. The same devices and order as the popover's; a value that is not current is a dash, as in
     the lines of the app's own devices. No section when there is no device to list. */
  const menu = rule => {
    const others = state().list.filter(d => !d.own && d.fresh !== "gone").sort((a, b) => b.parts.some(isLow) - a.parts.some(isLow));
    const text = p => p.why || p.old ? "—" : (p.pct != null ? p.pct + "%" : WORD[p.level]) + (p.charging ? ", charging" : "");
    const line = t => `<div role="menuitem">${t}</div>`;
    return others.length ? `${rule ? "<hr>" : ""}<div class="h dis" role="menuitem" aria-disabled="true">Other devices</div>${others.slice(0, 5).map(d => line(`${d.name}: ${d.parts.map(text).join(" · ")}`)).join("")}<div role="menuitem">All batteries</div>` : "";
  };
  const scenes = Object.fromEntries(Object.entries(STATES).filter(([id]) => id !== "bat-inputs").map(([id, [label]]) => [id, [label, { view: "batteries", f: { bat: id } }]]));
  for (const [id, label] of [["bat", "Text menu: other devices"], ["bat-low", "Text menu: low ones first"], ["bat-many", "Text menu: more than five"], ["bat-unknown", "Text menu: level not known"], ["bat-silent", "Text menu: battery service does not answer"], ["bat-none", "Text menu: no other devices"]])
    scenes["menu-" + id] = [label, { view: "batteries", f: { bat: id, tray: "menu" } }];
  return { on, ids, nav, page, tray, menu, scenes };
})();
