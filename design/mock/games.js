/* Games: what mouse, keyboard and headset do while a game runs, and gone afterwards. A game is a scene of its own kind (profiles.js):
   made from what the devices say, put on by the start of the game. Loaded before the main script of index.html, which calls it only while a
   state of this file is open, so every approved state is as before. Notes: NOTES.md, "Games". Values are made up.
   Approved 2026-12-27 by the coordinator, under the owner's delegation. */
const GAM = (() => {
  const at = () => FX() && S.f && S.f.gam;
  const go = (k, label, cls = "small", aria) => `<button class="btn ${cls}" data-fx="gam::${k}:" ${aria ? `aria-label="${aria}"` : ""}>${label}</button>`;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="gam::${o.to}:"` : ""}><span class="row-main"><span class="row-title ${o.dim ? "scn-dim" : ""}">${title}</span>${sub ? `<span class="row-sub ${o.err ? "scn-err" : ""}">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const val = t => `<span class="row-value">${t}</span>`;
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const spin = t => `<div class="status-line"><span class="spin-s"></span><span>${t}</span></div>`;
  const tick = (on, name) => `<button class="switch ${on ? "on" : ""}" role="switch" aria-checked="${on}" aria-label="${name}" data-toggle="gam"></button>`;
  const lead = t => `<p class="chk-lead">${t}</p>`;
  const banner = (cls, bold, rest, btn) => `<div class="banner ${cls}">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest}</span>${btn || ""}</div>`;

  /* The one sentence on what is looked at. */
  const LOOKS = "While this is on, Device Center looks every 5 seconds at the names of the programs you have running, and of a game from Steam at its number. It compares them with your games and keeps, shows and logs nothing else.";
  const HAND = "By hand only: the device may store this";
  /* What is not stored, and what happens when a device forgets it during a game. */
  const AGAIN = "This is not stored in the device. If it sleeps or is switched off during the game, it is set again when it wakes. A change you make with a button of the device just before it sleeps cannot be told from that.";
  const NOTHERE = "In this Flatpak, Device Center cannot see which programs run, so nothing changes with a game. The packages on the download page can.";

  const said = k => ({
    run: banner("info", "Hades is running.", "3 of 3 set at 20:14. They go back when it ends."),
    part: banner("warn", "Hades is running.", "2 of 3 set. Studio Cans is not connected, so Noise control was not changed."),
    hand: banner("info", "Hades is running.", "2 of 3 set. They go back when it ends. You changed DPI now on Basilisk V3 Pro yourself, so it stays."),
    gone: banner("info", "Hades is running.", "1 of 3 set. It goes back when the game ends. Basilisk V3 Pro is not plugged in now."),
    two: banner("info", "Hades is running.", "3 of 3 set at 20:14. SuperTuxKart runs too: the game that was started last counts."),
    woke: banner("info", "Hades is running.", "3 of 3 set at 20:14. They go back when it ends. Basilisk V3 Pro was away and got its values again at 20:52."),
    back: banner("info", "Hades has ended.", "Everything is back as it was, at 21:40. Each device confirmed it."),
    going: `<div class="group">${spin("Hades has ended. Putting back: 1 of 3…")}</div>`,
    kept: banner("info", "Hades has ended.", "Back as it was, but for DPI now on Basilisk V3 Pro: you changed that yourself."),
    away: banner("warn", "Hades has ended.", "Studio Cans is not connected, so Noise control was not put back. Connect it, then put it back.", go("back", "Put back")),
    failed: banner("warn", "Hades has ended.", "Basilisk V3 Pro did not confirm that DPI now is back at 1600. Nothing is tried again by itself.", go("back", "Put back")),
    crash: banner("warn", "Device Center closed while Hades was on.", "2 settings are back as they were. Studio Cans is not connected: Noise control is not.", go("back", "Put back")),
    unsaved: banner("warn", "Hades is running, but nothing was changed.", "The values from before could not be saved on this computer, and without them they could not be put back.")
  })[k];

  const list = k => `${head("Games")}${said(k) || ""}
    ${lead("What your mouse, keyboard and headset do while a game runs. When it ends, the values from before go back.")}
    <div class="group">${line("Hades", `3 settings on Basilisk V3 Pro and Studio Cans${["run", "part", "two", "woke", "hand", "gone"].includes(k) ? " · running" : ""}`, "", { to: "one" })}${line("SuperTuxKart", "1 setting on Basilisk V3 Pro · off", "", { to: "one" })}</div>
    <div class="chk-actions">${go("pick", "Add a game", "primary")}</div>
    <p class="footnote">They stay on while the game runs, also when another window is in front. When two of them run, the one that was started last counts. Meanwhile scenes do not switch by the program in front.</p>`;

  const pick = k => {
    const top = `${head("Add a game")}${lead("Choose the game.")}`;
    const other = `<div class="chk-actions">${go("once", "It is not in the list", "")}${go("list", "Cancel", "")}</div>`;
    if (k === "pickread") return `${top}<div class="group">${spin("Looking for games on this computer…")}</div>`;
    if (k === "picknone") return `${head("Add a game")}${lead("No games were found on this computer. Start the game once, and Device Center adds it.")}<div class="chk-actions">${go("once", "Start it once", "primary")}${go("list", "Cancel", "")}</div>`;
    return `${top}<div class="group"><div class="row noicon"><input class="scn-name" style="width:100%;text-align:left" placeholder="Search" aria-label="Search the games" maxlength="40"></div></div>
      ${grp("From Steam", [line("Hades", "In your games already", val("Added"), { dim: true }), line("Hollow Knight", "", "", { to: "new" }), line("Portal 2", "", "", { to: "new" })])}
      ${grp("Other games", [line("0 A.D.", "", "", { to: "new" }), line("SuperTuxKart", "In your games already", val("Added"), { dim: true })], "Read from Steam's own list and the menu of this computer. Nothing is sent.")}${other}`;
  };
  const once = k => `${head("Add a game")}${lead("Start the game now and wait until you see its first picture. Then come back here.")}
    ${k === "once" ? `<div class="group">${spin("Waiting for a program to start…")}</div>` : grp("Started since then", [line("factorio", "", "", { to: "new" }), line("factorio-helper", "", "", { to: "new" })], "Choose the game. If you are not sure, take the name that is most like it.")}
    <p class="footnote">While this page is open, Device Center looks at the names of all programs you start and shows them here. It forgets them when you leave the page.</p>
    <div class="chk-actions">${go("pick", "Cancel", "")}</div>`;

  const MOUSE = (sw) => grp("Basilisk V3 Pro", [
    line("DPI now", "800", tick(true, "DPI now")), line("Light: logo", "One colour, red", tick(true, "Light: logo")),
    line("Polling rate", HAND, val("1000 Hz"), { dim: true })], AGAIN);
  const make = k => `${head(k === "again" ? "Hades" : "Hollow Knight")}${lead("Set your devices now the way you want them in the game, then choose what to take over. You can set them back afterwards.")}
    ${k === "newnone" ? grp("Basilisk V3 Pro", [line("Nothing to choose", "This device may store everything it is told, so nothing can change with a game.", val("—"), { dim: true })]) : MOUSE()}
    ${k === "newnone" ? "" : grp("G502 X", [line("DPI now", "One of the steps in the mouse: 400, 800, 1600, 3200", tick(false, "DPI now of G502 X")), line("Profile in use", "2", tick(true, "Profile in use"))], "Nobody is known to have tried this kind of change on this model. The profile brings its own values for the rest of this device.")}
    ${k === "newnone" ? "" : grp("Studio Cans", [line("Noise control", "Noise cancelling", tick(true, "Noise control")), line("Equalizer", HAND, val("Bass boost"), { dim: true })])}
    <p class="footnote">Left out: Arctis 7+ is off or out of reach.</p>
    <div class="chk-actions">${go("one", "Save", "primary")}${go("list", "Cancel", "")}</div>`;

  const one = k => `${head("Hades")}${said(k === "oneon" ? "run" : k) || ""}
    <div class="group" style="margin-top:14px">${line("Change with this game", k === "one" ? "Off. Until you turn it on, Device Center does not look at what runs." : "On when Hades starts, back when it has ended", k === "flatpak" ? val("—") : tick(k !== "one", "Change with this game"))}</div>
    <p class="footnote">${k === "flatpak" ? NOTHERE : LOOKS}</p>
    ${grp("Basilisk V3 Pro", [line("DPI now", "", val("800")), line("Light: logo", "", val("One colour, red"))], AGAIN)}
    ${grp("Studio Cans", [line("Noise control", "", val("Noise cancelling"))], "Noise control changes at most once in 30 seconds this way, and what you change yourself stays.")}
    ${k === "del" ? `<div class="group" style="margin-top:14px">${line("Remove Hades?", "The game stays on your computer. Your devices stay as they are.", `<span class="row-actions">${go("oneon", "Keep")}${go("list", "Remove")}</span>`)}</div>` : `<div class="chk-actions">${go("again", "Set again from the devices", "")}${go("del", "Remove…", "")}</div>`}`;

  const page = () => {
    const k = at();
    if (k === "empty") return `${head("Games")}${lead("What your mouse, keyboard and headset do while a game runs: another DPI, another light, noise cancelling. When the game ends, the values from before go back.")}<div class="chk-actions">${go("pick", "Add a game", "primary")}</div>`;
    if (k === "listflat") return `${head("Games")}${banner("warn", "Not possible in this Flatpak.", NOTHERE)}${lead("You can still see and remove your games here.")}<div class="group">${line("Hades", "3 settings on Basilisk V3 Pro and Studio Cans", "", { to: "one" })}</div>`;
    if (k.startsWith("pick")) return pick(k);
    if (k.startsWith("once")) return once(k);
    if (["new", "newnone", "again"].includes(k)) return make(k);
    if (["one", "oneon", "del", "flatpak"].includes(k)) return one(k);
    return list(k);
  };
  const V = f => ({ view: "scenes", f: { gam: f } });
  const states = {
    "gm-settings": ["The row in Settings", { view: "settings", f: { gam: "row" } }], "gm-home": ["Home: a game is on", { view: "home", f: { gam: "home" } }], "gm-home-away": ["Home: one was not put back", { view: "home", f: { gam: "homeaway" } }],
    "gm-empty": ["None yet", V("empty")], "gm-list": ["The list", V("list")], "gm-flatpak": ["In the Flatpak", V("listflat")],
    "gm-pick": ["Add: which game", V("pick")], "gm-pick-reading": ["Add: looking", V("pickread")], "gm-pick-none": ["Add: none found", V("picknone")], "gm-once": ["Add: start it once", V("once")], "gm-once-found": ["Add: what was started", V("oncefound")],
    "gm-new": ["What the devices do", V("new")], "gm-new-none": ["Nothing can change with a game", V("newnone")],
    "gm-one": ["A game, off", V("one")], "gm-one-on": ["A game, on and running", V("oneon")], "gm-one-delete": ["Remove?", V("del")], "gm-one-flatpak": ["A game, in the Flatpak", V("flatpak")],
    "gm-run": ["It runs", V("run")], "gm-run-part": ["It runs, a device is away", V("part")], "gm-run-hand": ["It runs, the person changed something", V("hand")], "gm-run-gone": ["It runs, the mouse was unplugged since", V("gone")], "gm-run-two": ["Two run", V("two")], "gm-run-again": ["The mouse slept and got its values again", V("woke")], "gm-unsaved": ["The old values could not be saved", V("unsaved")],
    "gm-going": ["It ended: putting back", V("going")], "gm-back": ["Back as it was", V("back")], "gm-kept": ["The person changed something", V("kept")], "gm-away": ["A device is away", V("away")], "gm-failed": ["Not confirmed", V("failed")], "gm-crash": ["After a crash", V("crash")]
  };
  const inOne = () => /^(pick|once|new|again|one|del|flatpak)/.test(at());
  return {
    on: () => !!at(), open: () => S.view === "scenes" && !!at(), page,
    bar: () => `<button class="back" data-go="home">${I.back}Home</button>${inOne() ? `<button class="back in-up" data-fx="gam::list:">${I.back}<span>Games</span></button>` : ""}`,
    settings: () => at() ? grp("Games", [line("Games", "What your devices do while a game runs", I.chev)]) : "",
    home: () => { const k = at();
      if (k === "home") return `<div class="group">${line("Hades is running", "3 of 3 set. They go back when it ends.", I.chev)}</div>`;
      if (k === "homeaway") return `<div class="group">${line("Hades has ended", "Studio Cans is not connected, so Noise control was not put back.", go("back", "Put back"))}</div>`;
      return ""; },
    scenes: { "Games": states }
  };
})();
