/* Lights that follow: the light of a mouse or keyboard takes the colour of the screen, the level of the sound, or a sequence of the
   person's own. A row "Lights that follow" in the Lighting group of a device that can (one whose light changes are not stored in it),
   and one page. Loaded before the main script of index.html, which calls it only while a state of this file is open, so every approved
   state is as before. Notes: NOTES.md, "Lights that follow". The words are those of crates/dc-app/src/screens/live_lights.rs.
   Names and values are made up. */
const LVL = (() => {
  const at = () => FX() && S.f && S.f.lvl;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="lvl::${o.to}:"` : ""}><span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const lead = t => `<p class="chk-lead">${t}</p>`;
  const banner = (bold, rest) => `<div class="banner warn" role="status">${I.warn}<span class="grow"><b>${bold}</b> ${rest || ""}</span></div>`;
  const chips = (all, on, name, to) => `<div class="f-pick"><span class="chips" role="group" aria-label="${name}">${all.map((t, i) => `<button class="chip" aria-pressed="${on.includes(i)}" data-fx="lvl::${to ? to[i] : at()}:">${t}</button>`).join("")}</span></div>`;
  const LEAD = "The light takes the colour of the screen, follows how loud the computer plays, or goes through colours of your own. It is off until you switch it on, and off again when Device Center starts.";
  const NOTE = "Only lights whose change is not stored in the device follow, so its memory does not wear. The screen and the sound are read only while this is on, stay on this computer and are never stored. Stopping puts the light back as it was.";
  const SOURCES = ["Off", "The screen", "The sound", "Colours of my own"], TO = ["off", "screen", "sound", "own"];
  const COLOURS = ["White", "Red", "Orange", "Yellow", "Green", "Cyan", "Blue", "Purple"];
  const row = () => `${head("Razer Basilisk V3 Pro")}${grp("Lighting", [line("Lights that follow", "The colour of the screen, the sound, or colours of your own", "", { to: "off" })])}`;
  const page = () => {
    const k = at();
    if (k === "row") return row();
    const on = TO.indexOf(k === "sound-none" ? "sound" : k === "screen-none" ? "screen" : k === "failed" ? "screen" : k);
    const own = k === "own" ? grp("Colours, in the order you choose them", [chips(COLOURS, [1, 4, 6], "Colours")]) + grp("How fast", [chips(["Slow", "Medium", "Fast"], [1], "How fast")]) + grp("Change", [line("Fade from one to the next", "", `<button class="switch on" role="switch" aria-checked="true" aria-label="Fade" data-toggle="lvl"></button>`)]) : "";
    const sound = k === "sound" ? grp("Colour", [chips(COLOURS, [6], "Colour")]) : "";
    return `${head("Lights that follow")}${lead(LEAD)}
      ${k === "screen-none" ? banner("The screen cannot be read here.", "This works on Linux with X11 and on Windows.") : ""}${k === "sound-none" ? banner("The sound cannot be read here.", "On Linux it needs the program parec (PulseAudio or PipeWire).") : ""}${k === "failed" ? banner("Razer Basilisk V3 Pro did not take a colour.", "It is left as it is now. Choose again to try once more.") : ""}
      ${grp("Follow", [chips(SOURCES, [on], "Follow", TO)])}${own}${sound}
      ${grp("Devices", [line("Razer Basilisk V3 Pro", k === "off" ? "Can follow" : k === "failed" ? "Did not take a colour" : "Following", "")])}
      <p class="footnote">${NOTE}</p>`;
  };
  const V = k => ({ view: "follow", f: { lvl: k } });
  const states = {
    "The row": { "lv-row": ["On the page of a device that can follow", V("row")] },
    "The page": { "lv-off": ["Off", V("off")], "lv-screen": ["Following the screen", V("screen")], "lv-sound": ["Following the sound", V("sound")], "lv-own": ["Colours of my own", V("own")], "lv-screen-none": ["No screen on this desktop", V("screen-none")], "lv-sound-none": ["No way to hear the sound", V("sound-none")], "lv-failed": ["A device did not take a colour", V("failed")] }
  };
  return {
    on: () => !!at(), open: () => S.view === "follow" && !!at(), page,
    bar: () => `<button class="back" data-go="home">${I.back}Home</button>${at() === "row" ? "" : `<button class="back in-up" data-fx="lvl::row:">${I.back}<span>Razer Basilisk V3 Pro</span></button>`}`,
    scenes: Object.fromEntries(Object.entries(states).map(([g, s]) => [`Lights that follow: ${g[0].toLowerCase()}${g.slice(1)}`, s]))
  };
})();
