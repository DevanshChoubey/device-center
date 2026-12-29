/* A short visit in Corsair's special mode: the Ironclaw RGB Wireless by its cable and the Virtuoso XT take a change only there. Loaded after inputs.js,
   whose page it wraps, and after headsets.js: it draws only while a scene of this file is open (S.f.vis), so every approved scene is as before.
   Notes: NOTES.md, "A short visit in Corsair's special mode". Values are made up. */
const VIS = (() => {
  const at = () => FX() && S.f && S.f.vis;
  const MOUSE = "inironclaw", HEAD = "hsxt";
  const what = d => d.id === HEAD ? "headset" : "mouse";
  const B = (cls, bold, rest, btn) => `<div class="banner ${cls}" role="status">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest}</span>${btn || ""}</div>`;
  const banner = d => { const w = what(d), h = w === "headset";
    return { stuck: B("warn", `${d.name} may still be in Corsair's special mode.`, `${h ? "Turn it off and on again" : "Unplug it and plug it in again"} if its buttons or lights behave oddly. Device Center keeps trying to switch the mode off.`, fbtn("Try now", "vis::back:")),
      replugged: B("warn", `${d.name} is plugged in again and still in Corsair's special mode.`, "Its battery can keep it running without the cable. Device Center is switching the mode off; this line goes away when the mouse says that it is back.", fbtn("Try now", "vis::back:")),
      back: B("info", `${d.name} is back in its own mode.`, "You can change it again."),
      other: B("info", `Another program has this ${w}.`, `It is in Corsair's special mode already, and Device Center did not do that. Close iCUE, OpenLinkHub or ckb-next to change it here.`),
      wake: B("info", "This computer may have just woken up.", "Changes are on again in half a minute.") }[at()]
      || B("info", "A change takes a moment here.", `This ${w} takes a change only in a special mode of Corsair's. Device Center switches it on, makes the one change, and switches it off again. ${h ? "You hear a short pop, and its lights and buttons" : "Its lights and stored buttons"} may pause for that moment.`); };
  const locked = () => ["stuck", "replugged", "other", "wake"].includes(at());
  const line = d => ({ nonote: `<div class="status-line err" role="status">Nothing was sent. Device Center must first save a note on this computer, and that failed: the disk is full. ${fbtn("Try again", "vis::during:")}</div>`,
    during: fwait(`Waiting for ${d.name} to confirm 60%, and to be back in its own mode…`),
    failed: `<div class="status-line err" role="status">${d.name} did not confirm 60%. Still 100%. It is back in its own mode. ${fbtn("Try again", "vis::during:")}</div>` })[at()] || "";
  const bright = d => { const v = at() === "done" ? 60 : 100, off = locked() || at() === "during";
    return `${fr("Brightness", d.id === HEAD ? "Of the light on the headset" : "", `<span class="row-value">${v}%</span>`)}<div class="slider-row"><input type="range" min="0" max="100" value="${v}" aria-label="Brightness" aria-valuetext="${v}%" ${off ? "disabled" : ""}></div>${line(d)}`; };
  const chips = (title, sub, all, on) => `<div class="row noicon side"><span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub">${sub}</span>` : ""}</span></div><div class="f-pick"><span class="chips" role="group" aria-label="${title}">${all.map(t => `<button class="chip" aria-pressed="${t === on}" ${locked() || at() === "during" ? "disabled" : ""}>${t}</button>`).join("")}</span></div>`;
  const val = t => `<span class="row-value">${t}</span>`;
  const mouse = d => `${fgrp("DPI", [fr("DPI now", "", val("1600 DPI")), chips("Stage in use", "The stages themselves are set in Corsair's app", ["1", "2", "3"], "2")])}
    ${fgrp("Polling rate", [fr("Polling rate", "Only shown: a change makes this mouse leave the computer in the middle of the special mode.", val("1000 a second"))])}
    ${fgrp("Lighting", [bright(d)])}`;
  const head = d => `${fgrp("Microphone", [fr("Hear your own voice", "Also called sidetone or microphone monitoring", val("30 of 100")) + `<div class="slider-row"><input type="range" min="0" max="100" value="30" aria-label="Hear your own voice" ${locked() || at() === "during" ? "disabled" : ""}></div>`])}
    ${fgrp("Lights", [bright(d)])}
    ${fgrp("Power", [chips("Turn off when not used", "Minutes until an unused headset switches itself off", ["Never", "5", "10", "15", "30", "60", "90"], "15")])}`;
  const foot = d => `<p class="footnote">Every setting shows what the ${what(d)} last confirmed, in its own mode. Others have changed these settings on this model, but nobody has yet with Device Center. A change counts only when the ${what(d)} confirms it after the special mode is off.</p>`;
  const draw = (d, was) => { const a = was.indexOf('<div class="group-title">'); return `${a < 0 ? was : was.slice(0, a)}${banner(d)}${d.id === HEAD ? head(d) : mouse(d)}${foot(d)}`; };
  const page = INP.page; INP.page = d => d.id === MOUSE ? draw(d, page(d)) : page(d);
  const headset = TRY.headset; TRY.headset = (d, was) => d.id === HEAD ? draw(d, headset(d, was)) : headset(d, was);
  const s = (dev, f) => ({ view: "device", dev, f: { ...(dev === MOUSE ? { bat: "bat-inputs", "in.dev": dev } : {}), vis: f } });
  const T = { before: "Before a change", during: "During a change", done: "Changed", failed: "Not confirmed", nonote: "The note could not be saved: nothing is sent", stuck: "It did not come back", replugged: "Plugged in again, and still in that mode", back: "It came back later", other: "Another program has it", wake: "Just after sleep" };
  const of = (dev, p) => Object.fromEntries(Object.entries(T).filter(([k]) => dev === MOUSE || k !== "replugged").map(([k, t]) => [`${p}-${k}`, [t, s(dev, k)]]));
  Object.assign(INP.scenes, { "Corsair's special mode: a mouse": of(MOUSE, "vis-mouse"), "Corsair's special mode: a headset": of(HEAD, "vis-head") });
  return {};
})();
