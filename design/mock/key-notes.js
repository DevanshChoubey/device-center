/* Two settings of the app for keyboards and lights: a note when Caps Lock goes on or off, and lights that go dark with the screen.
   Proposed 2026-12-28, waits for a yes. Notes: NOTES.md, "Notes for keys, and lights with the screen". Shown only in its own scenes. */
const KNO = (() => {
  const style = document.createElement("style");
  style.textContent = `.kno-note { position: fixed; left: 50%; bottom: 84px; transform: translateX(-50%); z-index: 60; display: flex; align-items: center; gap: 12px; padding: 14px 22px; border-radius: 999px; background: var(--window); border: 1px solid var(--line); box-shadow: var(--shadow); font-size: 15px; font-weight: 600; }
.kno-note svg { width: 20px; height: 20px; } .kno-note.off { color: var(--text-2a); }`;
  document.head.append(style);
  const at = () => FX() && S.f && S.f.kno;
  const tick = (on, name) => `<button class="switch ${on ? "on" : ""}" role="switch" aria-checked="${on}" aria-label="${name}" data-toggle="kno"></button>`;
  const line = (title, sub, right) => `<div class="row noicon"><span class="row-main"><span class="row-title">${title}</span><span class="row-sub">${sub}</span></span>${right}</div>`;
  const A = `<svg viewBox="0 0 20 20" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M10 3.2l6 6.2h-3.2v3.4H7.2V9.4H4z"/><path d="M7.2 16.4h5.6"/></svg>`;
  const note = on => `<div class="kno-note ${on ? "" : "off"}" role="status">${A}<span>Caps Lock ${on ? "on" : "off"}</span></div>`;
  const on = () => at() !== "off";
  const why = { nonote: "This desktop does not let an app show such a note.", noscreen: "This desktop does not say when the screen goes off." };
  const settings = () => !at() ? "" : `<div class="group-title">Keyboards and lights</div><div class="group">
    ${line("Say when Caps Lock goes on or off", at() === "nonote" ? why.nonote : "A short note at the bottom of the screen. Only the state of Caps Lock is looked at, never what you type.", at() === "nonote" ? `<span class="row-value">Not here</span>` : tick(on(), "Say when Caps Lock goes on or off"))}
    ${line("Lights go off with the screen", at() === "noscreen" ? why.noscreen : "They come back when the screen does. Only on devices that do not store it: 2 of 3 now.", at() === "noscreen" ? `<span class="row-value">Not here</span>` : tick(on(), "Lights go off with the screen"))}</div>`;
  const V = f => ({ view: "settings", f: { kno: f } });
  return {
    settings, over: () => at() === "caps" ? note(true) : at() === "nocaps" ? note(false) : "",
    scenes: { "Keys and lights (proposed)": { "kn-off": ["Both off, as at first", V("off")], "kn-on": ["Both on", V("on")], "kn-caps": ["Caps Lock on", V("caps")], "kn-nocaps": ["Caps Lock off", V("nocaps")], "kn-nonote": ["No note on this desktop", V("nonote")], "kn-noscreen": ["The desktop does not say it", V("noscreen")] } }
  };
})();
