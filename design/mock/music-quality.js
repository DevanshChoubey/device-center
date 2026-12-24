/* Music quality: what the pages say while the sound of a connected headset is in call quality, and the switch on the headset's page.
   index.html calls MUS.lay(), after a page is drawn, and only a scene of this file changes anything, so every approved scene is as before.
   Approved 2026-12-24 by the coordinator, under the owner's delegation. Notes: NOTES.md, "Music quality".
   The state is the sound system's own reading. Nothing here is shown while the sound is in music quality, except the switch. */
const MUS = (() => {
  const NOW = "The sound is in call quality now.", USES = "An app is using the headset microphone, so music sounds worse.";
  const WAIT = "Waiting for the sound system to confirm…", KEEP = "Keep music quality", BACK = "Back to music quality";
  const SUB = "Apps use another microphone of this computer. The headset does not switch to call quality.";
  const SILENT = ["This computer has no other microphone.", "Apps hear nothing from you while music quality is kept."];
  /* b: the banner [kind, bold, rest, button]; c: the card's line and button; t: the tray's line, greyed out when not a button; s: the switch */
  const STATES = {
    "mq-music": ["Music quality: only the switch", { s: "off" }],
    "mq-reading": ["The sound system is being read", { s: "reading" }],
    "mq-call": ["In call quality now", { s: "off", b: ["warn", NOW, `${USES} With ${KEEP}, apps use another microphone of this computer.`, KEEP], c: ["In call quality: microphone in use", KEEP], t: ["In call quality: keep music quality", 1] }],
    "mq-wait": ["Asked, not confirmed yet", { s: "wait", b: ["warn", NOW, WAIT], c: ["In call quality. Waiting for the sound system…"], t: ["In call quality: keep music quality", 0] }],
    "mq-kept": ["Kept", { s: "on" }],
    "mq-failed": ["Not confirmed", { s: "failed", b: ["err", "The sound system did not accept the change.", "The sound is still in call quality.", "Try again"], c: ["Not changed: still in call quality", "Try again"], t: ["In call quality: keep music quality", 1] }],
    "mq-nomic": ["In call quality, no other microphone", { s: "off", b: ["warn", NOW, `${USES} This computer has no other microphone: with ${KEEP}, apps hear nothing from you.`, KEEP + "…"], c: ["In call quality: microphone in use", KEEP + "…"], t: ["In call quality: keep music quality…", 1] }],
    "mq-nomic-ask": ["The question before it, no other microphone", { s: "off", ask: 1, b: ["warn", NOW, `${USES} This computer has no other microphone: with ${KEEP}, apps hear nothing from you.`, KEEP + "…"] }],
    "mq-nomic-kept": ["Kept, no other microphone", { s: "silent" }],
    "mq-back": ["Kept, but the headset was set to its microphone (Linux)", { s: "on", b: ["warn", NOW, "The headset is set to use its microphone, although music quality is kept.", BACK], c: ["In call quality, though music is kept", BACK], t: ["In call quality: back to music quality", 1] }],
    "mq-mac-app": ["Kept, but an app chose the headset (Mac)", { s: "mac", b: ["warn", NOW, "An app chose the headset microphone itself. Choose another microphone in that app."], c: ["In call quality, though music is kept"], t: ["In call quality", 0] }],
    "mq-mac-nomic": ["No other microphone (Mac)", { s: "macnomic", b: ["warn", NOW, `${USES} This Mac has no other microphone to use instead.`], c: ["In call quality: microphone in use"], t: ["In call quality", 0] }],
    "mq-windows": ["In call quality (Windows)", { b: ["warn", NOW, `${USES} Windows does not let Device Center change that. Your microphones are listed in Settings > System > Sound > Input.`], c: ["In call quality: microphone in use"], t: ["In call quality", 0] }]
  };
  const at = () => FX() && S.f && STATES[S.f.mus] && STATES[S.f.mus][1];
  const el = html => { const t = document.createElement("template"); t.innerHTML = html; return t.content; };
  const btn = (l, cls) => `<button class="btn small ${cls || ""}" data-fx="mus:mq-wait:${l.endsWith("…") ? "mq-nomic-ask" : "mq-kept"}:mq-failed">${l}</button>`;
  const banner = ([k, b, t, l]) => `<div class="banner ${k === "err" ? "err" : "warn"}">${I.warn}<span class="grow"><b>${b}</b> ${t}</span>${l ? `<span class="f-acts">${btn(l, "primary")}</span>` : ""}</div>`;
  const group = s => {
    const on = ["on", "silent", "mac"].includes(s), dash = { reading: "Reading the sound system…", macnomic: "This Mac has no other microphone to use instead." }[s];
    return fgrp("When an app wants the microphone", [
      dash ? fr(KEEP, dash, fdash) : fr(KEEP, SUB, fsw(on, `mus:mq-wait:${on ? "mq-music" : "mq-kept"}:mq-failed`, KEEP, { pending: s === "wait" })),
      s === "wait" && fwait(WAIT), s === "failed" && ferr("The sound system did not accept the change. The headset still switches to call quality.", "mus:mq-wait:mq-kept:mq-failed")],
      s === "mac" || s === "macnomic" ? "On a Mac this works while Device Center is running." : "") +
      (s === "silent" ? banner(["warn", ...SILENT]) : "");
  };
  const ask = d => `<div class="scrim"><div class="dialog"><div class="dialog-icon" style="color:var(--orange)">${IF.micoff}</div><h2>Keep music quality without a microphone?</h2>
    <p>This computer has no other microphone. <b>Apps and calls hear nothing from you</b> while music quality is kept. You can turn it off at any time.</p>
    <div class="facts"><div><span>Device</span><b>${d.name}</b></div><div><span>Model</span><b>${d.model}</b></div><div><span>Part</span><b>Microphone</b></div><div><span>Effect</span><b>Off for apps on this computer</b></div></div>
    <div class="dialog-actions"><button class="btn" data-fx="mus::mq-nomic">Cancel</button><button class="btn primary" data-fx="mus:mq-wait:mq-nomic-kept:mq-failed">${KEEP}</button></div></div></div>`;
  function lay(page) {
    const st = at(); if (!st) return;
    if (S.view === "home" && st.c) {
      const main = page.querySelector('.card[data-dev="xm4"] .card-main');
      if (main) main.append(el(`<span class="mus-line">${st.c[0]}</span>${st.c[1] ? btn(st.c[1], "primary") : ""}`));
    }
    if (S.view === "device" && !S.sub) {
      const heads = [...page.querySelectorAll(".group-title")], more = heads.find(h => h.textContent === "More");
      if (st.b) heads[0].before(el(banner(st.b)));
      if (st.s && more) more.before(el(group(st.s)));
    }
    const menu = document.querySelector(".f-menu"), line = menu && [...menu.children].find(x => /ute microphone/.test(x.textContent));
    if (line && st.t) line.after(el(`<div role="menuitem" ${st.t[1] ? "" : 'aria-disabled="true" style="opacity:.45"'}>${st.t[0]}</div>`));
    if (st.ask) document.getElementById("dialog").innerHTML = ask(D.xm4);
  }
  const page = { view: "device", dev: "xm4" };
  const scenes = {};
  for (const [id, [label, st]] of Object.entries(STATES)) {
    scenes[id] = [label, { ...page, f: { mus: id } }];
    if (st.c) scenes[id + "-home"] = ["Home: " + label, { view: "home", f: { mus: id } }];
    if (st.t) scenes[id + "-tray"] = ["Tray: " + label, { view: "home", f: { mus: id, tray: "menu", mic: "call" } }];
  }
  return { lay, scenes: { "Music quality": scenes } };
})();
