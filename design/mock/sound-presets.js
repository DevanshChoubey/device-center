/* Sound presets stored in the headphones: a row on the Sound page and its page. Loaded before the main script of index.html,
   which calls it only while a scene of this file is open, so every approved scene is as before.
   Approved 2026-12-24 by the coordinator, under the owner's delegation. Notes: NOTES.md, "Sound presets in the headphones".
   The presets' numbers are the app's own (crates/dc-api/src/sound_preset.rs); what is in Manual is made up. */
const SPR = (() => {
  const NAMES = ["Clear Bass", "400 Hz", "1 kHz", "2.5 kHz", "6.3 kHz", "16 kHz"];
  const SETS = {
    voices: ["Voices", "Less bass and top end, so speech stands out", [-3, -1, 0, 0, -1, -3]],
    boom: ["Less boom", "Only less bass", [-4, -1, 0, 0, 0, 0]],
    night: ["Night", "Softer bass and treble", [-3, 0, 0, -1, -2, -3]]
  };
  const OLD = [2, 2, 3, 0, -1, 1];
  const line = v => NAMES.map((n, i) => `${n} ${v[i] > 0 ? "+" : ""}${v[i]}`).join(" · ");
  const P = { view: "device", dev: "xm4" }, C = f => ({ ...P, sub: "presets", f: { spr: f } });
  const STATES = {
    "presets-row": ["The row on the Sound page", { ...P, sub: "sound", f: { spr: "row" } }],
    "presets-other": ["Another preset is in use", C("other")], "presets-switching": ["Switching to Manual", C("switching")],
    "presets-ready": ["Manual is in use", C("ready")], "presets-ask": ["Asks before it replaces", C("ask")],
    "presets-waiting": ["Waiting", C("waiting")], "presets-checking": ["Checking that it was kept", C("checking")],
    "presets-stored": ["Stored", C("stored")], "presets-notkept": ["Not kept", C("notkept")],
    "presets-nocopy": ["The old values could not be saved", C("nocopy")],
    "presets-putting": ["Putting the original back", C("putting")], "presets-restored": ["The original is back", C("restored")],
    "presets-away": ["Headphones away", { ...C("away"), f: { spr: "away", "conn.xm4": "down" } }]
  };
  const at = () => FX() && S.f && S.f.spr;
  const btn = (k, l, cls, off, aria) => `<button class="btn small ${cls || ""}" data-fx="spr:${k}" aria-label="${aria || l}" ${off ? "disabled" : ""}>${l}</button>`;
  function page(d) {
    const k = at(), away = k === "away", busy = ["switching", "waiting", "checking", "putting"].includes(k);
    const other = ["other", "switching", "restored"].includes(k), kept = ["stored", "checking", "putting"].includes(k);
    const now = ["stored", "putting"].includes(k) ? SETS.voices[2] : OLD;
    const say = {
      switching: fwait(`Waiting for ${d.name} to switch to Manual…`), waiting: fwait(`Waiting for ${d.name} to confirm Voices…`),
      checking: fwait(`Checking that ${d.name} kept Voices…`), putting: fwait(`Putting the original back…`),
      stored: `<div class="status-line" role="status">${d.name} kept Voices.</div>`, restored: `<div class="status-line" role="status">The original is back in Manual, and Bright is in use again.</div>`,
      notkept: `<div class="status-line err" role="status">${d.name} did not confirm that it kept Voices. What Manual has now is shown above.</div>`,
      nocopy: `<div class="status-line err" role="status">What is in Manual could not be saved on this computer, so nothing was changed.</div>`
    }[k] || "";
    const slot = fr("Manual", away ? "Connect the headphones to see what is in it." : other ? "Bright is in use. The headphones show what is in Manual only while it is in use." : `Now in it: ${line(now)}`,
      away ? fdash : other ? btn("switching", "Switch to Manual", "", busy) : "");
    const list = Object.entries(SETS).map(([id, [t, sub, v]]) => {
      const ask = k === "ask" && id === "voices";
      return fr(t, `${sub}<br>${line(v)}`, kept && id === "voices" && k === "stored" ? '<span class="row-value">In Manual</span>' : btn("ask", "Store…", "", away || other || busy || ask, `Store ${t}`)) +
        (ask ? fr("Replace what is in Manual?", `Now in it: ${line(OLD)}. It is kept on this computer, so you can put it back.`, `<span class="row-actions">${btn("ready", "Cancel")}${btn("waiting", "Replace", "primary")}</span>`) : "");
    });
    const back = kept || away || k === "notkept" ? fgrp("Undo", [fr("Put the original back", `${line(OLD)}. Then Bright is in use again.`, btn("putting", "Put back", "", away || busy))]) : "";
    return fgrp("Where it is stored", [slot + say, fr("Custom 1 and Custom 2", "Not offered: nothing shows yet that the headphones keep a sound sent to them there.", fdash)]) +
      fgrp("Presets", [...list, fr("Closer to neutral", "Not offered: it needs a measurement of this model that may be shared, and how many decibels one step is.", fdash)],
        "Stored in the headphones, not on this computer. The presets are our own choice. They only lower, never raise, so loud passages do not distort because of them. The numbers are the headphones' own steps, not decibels.") + back;
  }
  return {
    open: () => S.sub === "presets" && !!at(), page,
    row: () => at() ? `<div class="group-title">Presets</div><div class="group">${fr("Sound presets", "Voices, Less boom, Night: stored in the headphones", I.chev)}</div>` : "",
    scenes: { "Sound presets": STATES }
  };
})();
