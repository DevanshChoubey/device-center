/* Every battery at the top of the tray: the popover (Windows, macOS), the same list as text in the native menu (Linux, and the
   right click everywhere), the hover text, the mark on the icon and its setting. Loaded before the main script of index.html, which
   calls it only while a scene of this file is open, but for the setting's row, which every Settings scene has.
   Approved 2026-12-24 by the coordinator, under the owner's delegation. Notes: NOTES.md, "Batteries in the tray".
   Names and values are made up. A battery: { pct } or { word } or { why }, with charging, and old: "14:05" when it is not current. */
const TBAT = (() => {
  const style = document.createElement("style");
  style.textContent = `
.tb-head { display: flex; align-items: baseline; justify-content: space-between; gap: 10px; padding: 8px 10px 6px; }
.tb-head b { font-size: 15px; font-weight: 600; } .tb-head span { font-size: 12px; color: var(--text-2a); }
.tb-row { display: flex; align-items: center; gap: 11px; height: 54px; padding: 0 10px; border-radius: 18px; cursor: pointer; width: 100%; border: 0; background: none; color: inherit; font: inherit; text-align: left; }
.tb-row:hover { background: var(--surface-2); }
.tb-ring { position: relative; width: 40px; height: 40px; flex-shrink: 0; display: grid; place-items: center; color: var(--text); }
.tb-ring .ringsvg { position: absolute; inset: 0; width: 40px; height: 40px; transform: rotate(-90deg); } .tb-ring > svg:last-child { width: 18px; height: 18px; }
.tb-row.old .tb-ring { color: var(--text-2a); }
.tb-main { flex: 1; min-width: 0; } .tb-main > * { display: block; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.tb-name { font-size: 13px; font-weight: 600; } .tb-sub { font-size: 12px; color: var(--text-2a); margin-top: 1px; }
.tb-vals { display: flex; gap: 10px; flex-shrink: 0; }
.tb-val { display: flex; flex-direction: column; align-items: flex-end; }
.tb-val b { display: flex; align-items: center; gap: 3px; font-size: 18px; font-weight: 500; font-family: var(--display); letter-spacing: -0.02em; white-space: nowrap; }
.tb-val.word b { font-size: 14px; font-weight: 600; letter-spacing: 0; }
.tb-vals.several .tb-val { align-items: center; min-width: 32px; } .tb-vals.several b { font-size: 14px; font-weight: 600; letter-spacing: 0; } .tb-val small { font-size: 11px; color: var(--text-2a); display: flex; align-items: center; gap: 1px; } .tb-val small svg { width: 10px; height: 10px; }
.tb-val.low b { color: var(--red-text); } .tb-val.old b { color: var(--text-2a); } .tb-val.none b { color: var(--text-3a); }
.tb-val svg { width: 12px; height: 12px; color: var(--green); }
.tb-more { border: 0; background: none; color: var(--accent); font-size: 12px; font-weight: 600; padding: 6px 10px 4px 61px; cursor: pointer; }
.tb-none { padding: 18px 24px 16px; text-align: center; color: var(--text-2a); font-size: 12px; } .tb-none svg { width: 26px; height: 26px; } .tb-none b { display: block; color: var(--text); font-size: 13px; margin: 6px 0 2px; }
.tb-tip { background: var(--card); border: 1px solid var(--line); border-radius: 8px; box-shadow: var(--shadow); padding: 7px 10px; font-size: 12px; white-space: pre-line; }
.tb-icons { display: flex; align-items: flex-end; gap: 18px; padding: 16px; background: var(--card); border: 1px solid var(--line); border-radius: 14px; } .tb-icons + .tb-icons { margin-top: 8px; }`;
  document.head.append(style);
  const S16 = p => `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${p}</svg>`;
  const ICON = {
    Mouse: S16('<rect x="4" y="1.8" width="8" height="12.4" rx="4"/><path d="M8 4.4v2.2"/>'),
    Keyboard: S16('<rect x="1.5" y="4" width="13" height="8.2" rx="1.6"/><path d="M4 6.8h.1M6.7 6.8h.1M9.3 6.8h.1M12 6.8h.1M5.5 9.7h5"/>'),
    "Game controller": S16('<path d="M5 4.5h6a3.4 3.4 0 0 1 3.3 2.8l.5 3a1.7 1.7 0 0 1-3 1.3L10.6 10H5.4l-1.2 1.6a1.7 1.7 0 0 1-3-1.3l.5-3A3.4 3.4 0 0 1 5 4.5z"/><path d="M5.6 6.3v1.8M4.7 7.2h1.8M10.6 7.2h.1"/>'),
    Headset: S16('<path d="M2.8 9.5V8a5.2 5.2 0 0 1 10.4 0v1.5"/><rect x="1.8" y="8.6" width="2.8" height="4.4" rx="1.3"/><rect x="11.4" y="8.6" width="2.8" height="4.4" rx="1.3"/>'),
    Earbuds: S16('<path d="M5.2 3a2.3 2.3 0 0 0-2.3 2.3c0 1.3.9 2.1 1.9 2.3V12M10.8 3a2.3 2.3 0 0 1 2.3 2.3c0 1.3-.9 2.1-1.9 2.3V12"/>'),
    Stylus: S16('<path d="M10.8 2.4l2.8 2.8-7.8 7.8-3.6.8.8-3.6z"/>')
  };
  ICON.Headphones = ICON.Headset;
  const dev = (name, kind, ...parts) => ({ name, kind, parts });
  const buds = (l, r, c) => dev("Commute Buds", "Earbuds", { part: "Left", ...l }, { part: "Right", ...r }, { part: "Case", ...c });
  const cans = dev("Studio Cans", "Headphones", { pct: 72 }), keys = dev("Desk Keyboard", "Keyboard", { word: "Normal" }), mouse = dev("Desk Mouse", "Mouse", { pct: 62 });
  const pad = dev("Sofa Controller", "Game controller", { pct: 35, charging: true }), pen = dev("Drawing Pen", "Stylus", { why: "not reported" });
  const ear = buds({ pct: 64 }, { pct: 61 }, { pct: 88 }), noCase = buds({ pct: 64 }, { pct: 61 }, { why: "not reported" });
  /* One order that does not jump: the app's own headphones and earbuds by name, then the others by name. A level never moves a row. */
  const LISTS = {
    none: [], one: [cans], three: [ear, cans, mouse],
    eight: [ear, cans, dev("Den Keyboard", "Keyboard", { pct: 84 }), keys, mouse, pen, pad, dev("Travel Mouse", "Mouse", { pct: 12 })],
    ten: [ear, cans, dev("Den Keyboard", "Keyboard", { pct: 84 }), keys, mouse, pen, dev("Game Headset", "Headset", { pct: 90 }), pad, dev("Spare Mouse", "Mouse", { pct: 48 }), dev("Travel Mouse", "Mouse", { pct: 12 })],
    long: [{ ...ear, name: "Priya's Commute Buds for the Early Train" }, { ...cans, name: "Studio Cans of the Editing Room, Second Floor" }],
    low: [buds({ pct: 64 }, { pct: 9 }, { pct: 88 }), cans, { ...keys, parts: [{ word: "Low" }] }, { ...mouse, parts: [{ pct: 12 }] }],
    charging: [buds({ pct: 34, charging: true }, { pct: 31, charging: true }, { pct: 88 }), { ...cans, parts: [{ pct: 12, charging: true }] }, pad],
    old: [buds({ pct: 64, old: "14:05" }, { pct: 61, old: "14:05" }, { pct: 88, old: "14:05" }), cans, { ...keys, parts: [{ word: "Normal", old: "14:05" }] }, { ...mouse, parts: [{ pct: 9, old: "14:05" }] }],
    unknown: [noCase, { ...cans, parts: [{ why: "not read yet" }] }, pen]
  };
  const at = () => FX() && S.f && S.f.tb, how = () => (S.f && S.f.tbas) || "pop";
  const low = p => !p.old && !p.charging && (p.pct != null ? p.pct <= 15 : p.word === "Low" || p.word === "Critical");
  /* A case that says nothing is left out while an earbud says something (as on Home's cards). */
  const parts = d => d.parts.filter(p => !(p.part === "Case" && p.why && d.parts.some(x => !x.why)));
  const isLow = d => d.parts.some(low), text = p => p.why ? "—" : p.pct != null ? p.pct + "%" : p.word;
  /* The ring shows the lowest earbud, never the case; a word has no arc, an unknown level a dashed track. */
  const ring = d => {
    const all = d.parts.filter(p => !p.why && p.part !== "Case"), pcts = all.filter(p => p.pct != null), p = pcts.sort((a, b) => a.pct - b.pct)[0], r = 18.5, c = 2 * Math.PI * r;
    const track = `<circle cx="20" cy="20" r="${r}" fill="none" stroke="var(--fill-2)" stroke-width="2.5" ${all.length ? "" : 'stroke-dasharray="2.5 3.5"'}/>`;
    const col = p && (p.old ? "var(--text-3)" : p.charging ? "var(--green)" : p.pct <= 15 ? "var(--red)" : p.pct <= 30 ? "var(--orange)" : "var(--green)");
    return `<svg class="ringsvg" viewBox="0 0 40 40">${track}${p ? `<circle cx="20" cy="20" r="${r}" fill="none" stroke="${col}" stroke-width="2.5" stroke-linecap="round" stroke-dasharray="${c}" stroke-dashoffset="${c * (1 - p.pct / 100)}"/>` : ""}</svg>`;
  };
  /* Beside several values there is no room for both, so the state takes the place of the kind: a time is never cut. */
  const sub = d => { const p = parts(d), old = p.find(x => x.old), why = p.every(x => x.why) && p[0].why; const state = [isLow(d) && "low", p.some(x => x.charging) && "charging", old && "from " + old.old, why].filter(Boolean).join(" · "); return p.length > 1 && state ? state[0].toUpperCase() + state.slice(1) : [d.kind, state].filter(Boolean).join(" · "); };
  const val = p => `<span class="tb-val ${p.why ? "none" : p.old ? "old" : low(p) ? "low" : ""} ${p.word ? "word" : ""}"><b>${p.charging && !p.part ? I.bolt : ""}${text(p)}</b>${p.part ? `<small>${p.charging ? I.bolt : ""}${p.part}</small>` : ""}</span>`;
  const row = d => `<button class="tb-row ${parts(d).every(p => p.old || p.why) ? "old" : ""}" aria-label="${line(d)}"><span class="tb-ring">${ring(d)}${ICON[d.kind]}</span><span class="tb-main"><span class="tb-name">${d.name}</span><span class="tb-sub">${sub(d)}</span></span><span class="tb-vals ${parts(d).length > 1 ? "several" : ""}">${parts(d).map(val).join("")}</span></button>`;
  const MOST = 8;
  const rest = l => { const r = l.slice(MOST), n = r.filter(isLow).length; return r.length ? `${r.length} more${n ? `, ${n} low` : ""}` : ""; };
  const pop = l => {
    const n = l.filter(isLow).length, more = rest(l);
    return (l.length ? `<div class="tb-head"><b>Batteries</b><span>${l.length} connected${n ? ` · ${n} low` : ""}</span></div>${l.slice(0, MOST).map(row).join("")}${more ? `<button class="tb-more">${more}</button>` : ""}` :
      `<div class="tb-none">${I.battery}<b>No batteries to show</b>Connected devices appear here.</div>`) +
      `<div class="tray-foot"><button>Open Device Center</button><button>Settings…</button><button aria-label="Quit Device Center">Quit</button></div>`;
  };
  /* The native menu: the same devices in the same order, one line each. A line opens the device's page. */
  const line = d => { const ps = parts(d), one = ps.length > 1 && ps.every(p => p.old) && ps[0].old; return `${d.name}${one ? ` (${one})` : ""}: ${ps.map(p => `${p.part ? (p.part === "Case" ? "Case " : p.part[0] + " ") : ""}${text(p)}${p.old && !one ? ` (${p.old})` : ""}${p.charging ? ", charging" : low(p) && p.pct != null ? ", low" : ""}`).join(" · ")}`; };
  const menu = l => {
    const it = (t, c, a) => `<div class="${c || "h"}" role="menuitem" ${a || ""}><span>${t}</span></div>`, own = l.filter(d => /^(Headphones|Earbuds)$/.test(d.kind)), more = rest(l);
    return `<div class="f-menu" role="menu">${l.length ? l.slice(0, MOST).map(d => it(line(d))).join("") + (more ? it(more) : "") + it("All batteries") + "<hr>" : ""}` +
      own.map(d => it(d.name, "h dis", 'aria-disabled="true"') + (d.kind === "Headphones" ? it("Noise Cancelling", "on") + it("Ambient Sound", " ") + it("Off", " ") : "") + it("Disconnect", " ")).join("<hr>") + (own.length ? "<hr>" : "") +
      it("Open Device Center") + it("Settings…") + it("Quit") + "</div>";
  };
  /* Hover: the lowest three that are known now, low ones first; each names its part. Without one, the app's name. */
  const tip = l => {
    const best = d => d.parts.filter(p => !p.why && !p.old).sort((a, b) => rank(a) - rank(b))[0];
    const rank = p => p.word === "Critical" ? 0 : low(p) && p.pct != null ? 1 + p.pct : p.word === "Low" ? 100 : p.pct != null ? 200 + p.pct : 400;
    const all = l.map(d => [d.name, best(d)]).filter(x => x[1]).sort((a, b) => rank(a[1]) - rank(b[1]));
    return `<div class="tb-tip" role="tooltip">${all.slice(0, 3).map(([n, p]) => `${n}: ${p.part ? p.part.toLowerCase() + " " : ""}${text(p)}${p.charging ? ", charging" : ""}`).join("\n") + (all.length > 3 ? `\n${all.length - 3} more` : "") || "Device Center"}</div>`;
  };
  const app = (px, mark) => `<svg viewBox="0 0 256 256" style="width:${px}px;height:${px}px"><rect width="256" height="256" rx="56" fill="#4f5dff"/><path d="M60 148V128a68 68 0 0 1 136 0V148" fill="none" stroke="#fff" stroke-width="22" stroke-linecap="round"/><rect x="44" y="132" width="52" height="80" rx="20" fill="#fff"/><rect x="160" y="132" width="52" height="80" rx="20" fill="#fff"/>${mark ? '<circle cx="196" cy="60" r="60" fill="#fff"/><circle cx="196" cy="60" r="44" fill="#ff3b30"/>' : ""}</svg>`;
  const icons = () => [false, true].map(m => `<div class="tb-icons">${[16, 22, 32, 64].map(px => app(px, m)).join("")}</div>`).join("");
  const html = () => { const l = LISTS[at()] || []; return { pop: () => pop(l), menu: () => menu(l), tip: () => tip(l), icon: icons, click: () => pop(l) }[how()](); };
  /* Settings, under "Show in menu bar / system tray": off by default, and not there while the tray is off or missing. */
  const there = () => fv("tray") !== "none" && fv("tray") !== "os" && fv("s.tray", "on") === "on";
  /* Windows and macOS only, off by default, over the mark: while it is off a click on the icon opens the app's window. */
  const click = () => there() && at() && how() === "click" ? fr("Show the batteries when I click the tray icon", "New, and not tried on many computers yet. While off, a click opens this window.", fsw(fv("s.click", "off") === "on", `s.click::${fv("s.click", "off") === "on" ? "off" : "on"}:`, "Show the batteries when I click the tray icon")) : "";
  const setting = () => click() + (there() ? fr("Mark the tray icon when a battery is low", "A red dot on the icon, until no connected device is low.", fsw(fv("s.mark", "off") === "on", `s.mark::${fv("s.mark", "off") === "on" ? "off" : "on"}:`, "Mark the tray icon")) : "");
  const LABEL = { none: "No device", one: "One device", three: "Three devices", eight: "Eight devices", ten: "More than eight", long: "Long names", low: "Low", charging: "Charging", old: "Values that are not current", unknown: "Not known" };
  const scene = (id, as, view) => ({ view: view || "home", f: { tb: id, tbas: as } });
  const scenes = Object.fromEntries([...Object.entries(LABEL).map(([id, l]) => ["tb-" + id, [l, scene(id, "pop")]]), ...Object.entries(LABEL).map(([id, l]) => ["tb-menu-" + id, ["Text menu: " + l, scene(id, "menu")]]),
    ...["none", "three", "low", "old"].map(id => ["tb-tip-" + id, ["Hover text: " + LABEL[id], scene(id, "tip")]]), ["tb-icon", ["The mark on the icon, and its setting", scene("low", "icon", "settings")]], ["tb-click", ["The setting for the popover (Windows, macOS)", scene("three", "click", "settings")]]]);
  return { on: () => !!at(), panel: () => how() === "pop" || how() === "click", html, setting, scenes };
})();
