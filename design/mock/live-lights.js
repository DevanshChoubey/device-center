/* Lights that follow: the light of a mouse or keyboard takes the colour of the screen, the level of the sound, or a sequence of the
   person's own. A row "Lights that follow" in the Lighting group of a device that can (one whose light changes are not stored in it),
   and one page. A colour chip has a dot of its colour. Loaded before the main script of index.html, which calls it only while a state of this file is open, so every approved
   state is as before. Notes: NOTES.md, "Lights that follow". The words are those of crates/dc-app/src/screens/live_lights.rs.
   Names and values are made up. */
const LVL = (() => {
  const at = () => FX() && S.f && S.f.lvl;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="lvl::${o.to}:"` : ""}><span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const lead = t => `<p class="chk-lead">${t}</p>`;
  const banner = (bold, rest) => `<div class="banner warn" role="status">${I.warn}<span class="grow"><b>${bold}</b> ${rest || ""}</span></div>`;
  const chips = (all, on, name, to, dots) => `<div class="f-pick" style="padding-top:14px"><span class="chips" role="group" aria-label="${name}">${all.map((t, i) => `<button class="chip" aria-pressed="${on.includes(i)}" data-fx="lvl::${to ? to[i] : at()}:">${dots ? `<span aria-hidden="true" style="width:10px;height:10px;border-radius:50%;background:${DOTS[i]};border:1px solid rgba(128,128,128,.5)"></span>` : ""}${t}</button>`).join("")}</span></div>`;
  const DOTS = ["#ffffff", "#ff0000", "#ff8000", "#ffff00", "#00ff00", "#00ffff", "#0000ff", "#a000ff"];
  const LEAD = "The light takes the colour of the screen, follows how loud the computer plays, or goes through colours of your own. It is off until you switch it on, and off again when Device Center starts.";
  const NOTE = "Only lights whose change is not stored in the device follow, so its memory does not wear. The screen and the sound are read only while this is on, stay on this computer and are never stored. Stopping puts the light back as it was.";
  const SOURCES = ["Off", "The screen", "The sound", "Colours of my own"], TO = ["off", "screen", "sound", "own"];
  const COLOURS = ["White", "Red", "Orange", "Yellow", "Green", "Cyan", "Blue", "Purple"];
  const row = () => `${head("Razer Basilisk V3 Pro")}${grp("Lighting", [line("Lights that follow", "The colour of the screen, the sound, or colours of your own", "", { to: "off" })])}`;
  const page = () => {
    const k = at();
    if (k === "row") return row();
    const on = TO.indexOf(["sound-none", "flatpak"].includes(k) ? "sound" : ["screen-none", "failed", "quiet", "paused", "changed", "unkept", "unkept-colour"].includes(k) ? "screen" : k);
    const own = k === "own" ? grp("Colours, in the order you choose them", [chips(COLOURS, [1, 4, 6], "Colours", null, true)]) + grp("How fast", [chips(["Slow", "Medium", "Fast"], [1], "How fast")]) + grp("Change", [line("Fade from one to the next", "", `<button class="switch on" role="switch" aria-checked="true" aria-label="Fade" data-toggle="lvl"></button>`)]) : "";
    const sound = k === "sound" ? grp("Colour", [chips(COLOURS, [6], "Colour", null, true)]) : "";
    return `${head("Lights that follow")}${lead(LEAD)}
      ${k === "screen-none" ? banner("The screen cannot be read here.", "This works on Linux with X11 and on Windows.") : ""}${k === "sound-none" ? banner("The sound cannot be read here.", "On Linux it needs the programs parec and pactl (PulseAudio or PipeWire).") : ""}${k === "flatpak" ? banner("The sound cannot be read here.", "Sound is not available in the Flatpak.") : ""}${k === "quiet" ? banner("It does not follow right now.", "The screen could not be read. It is tried again.") : ""}${k === "unkept" ? banner("The old light could not be written down.", "No light follows without it. It is tried again.") : ""}${k === "unkept-colour" ? banner("The colour could not be written down.", "The old light is kept. No further colour is sent until it can be; it is tried again.") : ""}${k === "paused" ? `<div class="banner info" role="status">${I.info}<span class="grow"><b>Paused.</b> A game, a scene or the dark screen has the lights.</span></div>` : ""}${k === "failed" ? banner("Razer Basilisk V3 Pro did not take a colour.", "It is left as it is now. Choose again to try once more.") : ""}
      ${grp("Follow", [chips(SOURCES, [on], "Follow", TO)])}${own}${sound}
      ${grp("Devices", [line("Razer Basilisk V3 Pro", k === "off" ? "Can follow" : k === "failed" ? "Did not take a colour" : k === "changed" ? "Paused: its light was changed. Choose again to follow." : "Following", "")])}
      <p class="footnote">${NOTE}</p>`;
  };
  const V = k => ({ view: "follow", f: { lvl: k } });
  const states = {
    "The row": { "lv-row": ["On the page of a device that can follow", V("row")] },
    "The page": { "lv-off": ["Off", V("off")], "lv-screen": ["Following the screen", V("screen")], "lv-sound": ["Following the sound", V("sound")], "lv-own": ["Colours of my own", V("own")], "lv-screen-none": ["No screen on this desktop", V("screen-none")], "lv-sound-none": ["No way to hear the sound", V("sound-none")], "lv-failed": ["A device did not take a colour", V("failed")], "lv-flatpak": ["Sound in the Flatpak", V("flatpak")], "lv-quiet": ["It does not follow right now", V("quiet")], "lv-paused": ["Paused by a scene or game", V("paused")], "lv-changed": ["A light changed by hand", V("changed")], "lv-unkept": ["The old light cannot be written", V("unkept")], "lv-unkept-colour": ["A colour cannot be written", V("unkept-colour")] }
  };
  return {
    on: () => !!at(), open: () => S.view === "follow" && !!at(), page,
    bar: () => `<button class="back" data-go="home">${I.back}Home</button>${at() === "row" ? "" : `<button class="back in-up" data-fx="lvl::row:">${I.back}<span>Razer Basilisk V3 Pro</span></button>`}`,
    scenes: Object.fromEntries(Object.entries(states).map(([g, s]) => [`Lights that follow: ${g[0].toLowerCase()}${g.slice(1)}`, s]))
  };
})();
