/* Scenes: our own named sets of settings, put on by hand, from the tray, by a shortcut or by the program in front, and the file they
   travel in. They are called "Scenes" because "profile" already means what a mouse or keyboard has stored in itself. Loaded before the
   main script of index.html, which calls it only while a state of this file is open, so every approved state is as before.
   Approved 2026-12-24 by the coordinator, under the owner's delegation. Notes: NOTES.md, "Scenes". Values are made up. */
const SCN = (() => {
  const at = () => FX() && S.f && S.f.scn;
  const go = (k, label, cls = "small", aria) => `<button class="btn ${cls}" data-fx="scn::${k}:" ${aria ? `aria-label="${aria}"` : ""}>${label}</button>`;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="scn::${o.to}:"` : ""}><span class="row-main"><span class="row-title ${o.dim ? "scn-dim" : ""}">${title}</span>${sub ? `<span class="row-sub ${o.err ? "scn-err" : ""}">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const val = t => `<span class="row-value">${t}</span>`;
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const spin = t => `<div class="status-line"><span class="spin-s"></span><span>${t}</span></div>`;
  const tick = (on, name) => `<button class="switch ${on ? "on" : ""}" role="switch" aria-checked="${on}" aria-label="${name}" data-toggle="scn"></button>`;

  const OFFICE = "3 settings on Studio Cans and Basilisk V3 Pro", GAME = "2 settings on Basilisk V3 Pro and Arctis 7+";
  const banner = (cls, bold, rest) => `<div class="banner ${cls}">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest}</span></div>`;
  const result = k => ({
    run: `<div class="group">${spin("Putting on Office: 1 of 3 set…")}</div>`,
    done: banner("info", "Office: 3 of 3 set.", "Each device confirmed it, at 14:32."),
    part: banner("warn", "Office: 2 of 3 set.", "Basilisk V3 Pro did not confirm: DPI now. Nothing is tried again by itself."),
    away: banner("warn", "Office: 1 of 3 set.", "Basilisk V3 Pro is not connected, so DPI now and Light were not changed.")
  })[k];
  // Under a group of programs: what the app looks at, and what is special about noise control.
  const LOOKS = "While this is on, Device Center looks at the name of the program in front and compares it with your lists. The name stays on this computer and is never sent or logged.";
  const NOISE = "Noise control changes at most once in 30 seconds this way, and what you change yourself stays.";
  // Why a desktop has no way. The last is no "never": turning the switch off and on tries again.
  const WHY = {
    gnome: "Not possible on this desktop: GNOME on Wayland does not tell other programs which one is in front. In a GNOME session on X11, where there is one, it works.",
    desktop: "Not possible on this desktop: it does not tell other programs which one is in front.",
    sandbox: "Not possible in this Flatpak: it would need one more permission to ask Plasma which program is in front.",
    failed: "The desktop did not say which program is in front. Turn it off and on to try again.",
    // Under the programs of a scene in which nothing may be switched that way.
    nothing: "A program changes nothing in this scene: its devices may store all of it. Put it on by hand, from the tray or by a shortcut."
  };
  const byProgram = k => {
    if (k === "gnome") return grp("By program", [line("Switch by the program in front", WHY.gnome, `<span class="row-value">—</span>`)]);
    const on = k === "on" || k === "nolists", t = "Switch by the program in front";
    return grp("By program", [line(t, k === "nolists" ? "On, but no scene has a program yet. Add one on the page of a scene." : on ? "Puts a scene on when one of its programs has been in front for some seconds." : "Off. Device Center does not look at which program is in front.", tick(on, t)), on && `<div class="row noicon side"><span class="row-main"><span class="row-title">When none of them is in front</span></span></div><div class="f-pick"><span class="chips"><button class="chip" aria-pressed="true">Change nothing</button><button class="chip" aria-pressed="false">Office</button><button class="chip" aria-pressed="false">Game</button></span></div>`], LOOKS);
  };
  const list = (said, prog) => `${head("Scenes")}${said || ""}
    <p class="chk-lead">A scene sets several things at once, on one or more devices.</p>
    <div class="group">${line("Office", OFFICE, go("run", "Put on", "small", "Put on Office"), { to: "one" })}${line("Game", GAME, go("run", "Put on", "small", "Put on Game"), { to: "one" })}</div>
    <div class="chk-actions">${go("new", "New scene", "primary")}</div>
    ${grp("Keys and equalizers", [line("Buttons of my Basilisk", "2 buttons on Basilisk V3 Pro", go("run", "Put on", "small", "Put on Buttons of my Basilisk"), { to: "keys" }), line("Podcasts", "Equalizer on Studio Cans", go("run", "Put on", "small", "Put on Podcasts"), { to: "eq" })], "A device stores what its keys do, so these are only put on by hand.")}
    ${byProgram(prog || "off")}${file()}`;
  const file = () => grp("File", [line("Export", "Scenes, keys and equalizers in one text file. No addresses, serial numbers or names of your devices, of you or of this computer.", go("exported", "Export")), line("Import", "Shows what is in a file first. Nothing is sent to a device.", go("choose", "Choose file…"))]);

  const one = (o = {}) => `${head("Office")}${o.result || ""}
    <div class="chk-actions">${go("run", "Put on", "primary")}${go("new", "Set again from the devices", "")}${o.del ? "" : go("del", "Delete…", "")}</div>
    ${o.del ? `<div class="group" style="margin-top:14px">${line("Delete Office?", "Your devices stay as they are.", `<span class="row-actions">${go("one", "Keep")}${go("list", "Delete")}</span>`)}</div>` : ""}
    ${grp("Studio Cans", [line("Noise control", "", val("Noise cancelling"))])}
    ${grp("Basilisk V3 Pro", [line("DPI now", "By hand only: the device may store this", val("1000")), line("Light: logo", "By hand only: the device may store this", val("One colour, white"))])}
    ${o.prog === "gnome" ? grp("Programs", [line("Programs", WHY.gnome, val("—"))])
      : grp("Programs", [...(o.prog === "none" ? [line("No programs", "The scene is put on by hand, from the tray or by a shortcut.", "")] : [line("steam_app_1086940", "", go("one", "Remove", "small", "Remove steam_app_1086940")), line("Blender", "", go("one", "Remove", "small", "Remove Blender"))]),
        o.prog === "pick" ? line("Bring the program to the front now", "The next one in front is added", go("one", "Cancel")) : line("Add a program", "Then bring it to the front once", go("pick", "Add…"))], o.prog === "none" ? "" : o.prog === "on" ? NOISE : "Switching by program is off. Turn it on under Scenes.")}
    ${grp("Shortcut", [o.prog === "gnome" ? line("Put on Office", "This desktop does not offer global shortcuts to apps. In its keyboard settings, you can bind this command instead: dcx scene use Office", val("—")) : line("Put on Office", o.keys || "Not set", go("one", o.keys ? "Change…" : "Set…"))], "Up to three scenes can have a shortcut.")}`;

  const make = (k) => {
    const name = `<div class="group"><div class="row noicon"><span class="row-main"><span class="row-title">Name</span></span><input class="scn-name" value="${k === "taken" ? "Office" : "Evening"}" aria-label="Name of the scene" maxlength="40"></div><div class="row noicon"><span class="row-main"><span class="row-title">What it holds</span></span><span class="seg"><button class="on">Settings</button><button>Keys</button><button>Equalizer</button></span></div></div>${k === "taken" ? `<div class="chk-note err">There is one called Office already. Saving replaces it.</div>` : ""}`;
    if (k === "nothing") return `${head("New scene")}<p class="chk-lead">Nothing can be read now. Connect a device or switch it on, and its settings are listed here.</p>`;
    return `${head("New scene")}<p class="chk-lead">Set your devices the way you like them first. The scene takes what they say now.</p>${name}
      ${grp("Studio Cans", [line("Noise control", "Noise cancelling", tick(true, "Noise control")), line("Equalizer", "Bass boost", tick(true, "Equalizer")), line("Speak-to-chat", "Off", tick(false, "Speak-to-chat"))])}
      ${k === "reading" ? `<div class="group-title">Basilisk V3 Pro</div><div class="group">${spin("Reading its settings…")}</div>` : grp("Basilisk V3 Pro", [line("DPI now", "1000", tick(true, "DPI now")), line("Light: logo", "One colour, white", tick(true, "Light: logo")), line("Polling rate", "Not read, so it cannot be in the scene", val("—"), { dim: true })])}
      <p class="footnote">Left out: Gym Buds is not connected.</p>
      <div class="chk-actions">${go("list", k === "taken" ? "Replace" : "Save scene", "primary")}${go("list", "Cancel", "")}</div>`;
  };
  const imported = k => ({
    choose: `${head("Import")}<p class="chk-lead">These files are in your Downloads folder. You can also drop another one on this page.</p><div class="group">${line("device-center-scenes-2026-12-24.json", "", "", { to: "import" })}</div><div class="chk-actions">${go("choose", "Look again", "")}${go("list", "Cancel", "")}</div>`,
    none: `${head("Import")}<p class="chk-lead">Put the file into your Downloads folder, or drop it on this page. Its name starts with device-center-scenes.</p><div class="chk-actions">${go("choose", "Look again", "")}${go("list", "Cancel", "")}</div>`,
    ok: `${head("Import")}<p class="chk-lead">This is what the file has. Nothing is sent to a device: you put a scene on yourself.</p>
      ${grp("Scenes", [line("Office", "Replaces yours · 3 settings on Studio Cans and Basilisk V3 Pro", tick(true, "Office")), line("Travel", "New · 2 settings on WH-1000XM4", tick(true, "Travel")), line("Racing", "New · 1 setting on G502 X, which is not on this computer", tick(true, "Racing"))])}
      ${grp("Keys and equalizers", [line("Buttons of my Basilisk", "New · 2 buttons on Basilisk V3 Pro", tick(true, "Buttons of my Basilisk"))])}
      <p class="footnote">Programs have other names on other systems, so you may have to add them again on the page of the scene. Taking scenes with programs turns switching by program off.</p>
      <div class="group-title">In detail</div><div class="group"><div class="chk-text">Office
  WH-1000XM4: Noise control: Noise cancelling
  Razer Basilisk V3 Pro: DPI now: 1000
Travel
  WH-1000XM4: Noise control: Ambient sound, level 12
  WH-1000XM4: Equalizer: Off
Racing
  Logitech G502 X: Polling rate: 1000 Hz
  Programs: ACC.exe
Buttons of my Basilisk
  Razer Basilisk V3 Pro: Button 4: Copy (Ctrl C)</div></div>
      <div class="chk-actions">${go("imported", "Import 4", "primary")}${go("list", "Cancel", "")}</div>`,
    bad: `${head("Import")}${banner("warn", "This file was not imported.", "It asks for a resolution of 90000 DPI, which no device here takes.")}
      <p class="chk-lead">Nothing was changed. A file is taken whole or not at all.</p><div class="chk-actions">${go("choose", "Choose another file…", "primary")}${go("list", "Back to Scenes", "")}</div>`
  })[k];
  const page = () => {
    const k = at();
    switch (k) {
      case "empty": return `${head("Scenes")}<p class="chk-lead">A scene sets several things at once, on one or more devices: "Office" can turn noise cancelling on, make the light white and set the DPI to 1000.</p><div class="chk-actions">${go("new", "New scene", "primary")}</div>${byProgram("off")}${file()}`;
      case "list": return list(); case "run": case "done": case "part": case "away": return list(result(k));
      case "progon": return list("", "on"); case "nolists": return list("", "nolists"); case "gnome": return list("", "gnome");
      case "exported": return list(banner("info", "Saved in your Downloads folder", "as device-center-scenes-2026-12-24.json."));
      case "notexported": return list(banner("warn", "The file could not be saved", "in your Downloads folder."));
      case "imported": return list(banner("info", "4 imported.", "Nothing was sent to a device. Put a scene on when you want it."));
      case "one": return one(); case "del": return one({ del: true }); case "pick": return one({ prog: "pick" }); case "noprog": return one({ prog: "none" }); case "follows": return one({ prog: "on" });
      case "onegnome": return one({ prog: "gnome" }); case "keysset": return one({ keys: "Ctrl Alt 1" }); case "onepart": return one({ result: result("part") });
      case "keys": return `${head("Buttons of my Basilisk")}<div class="chk-actions">${go("run", "Put on", "primary")}${go("list", "Delete…", "")}</div>${grp("Basilisk V3 Pro", [line("Button 4", "", val("Ctrl C")), line("Button 5", "", val("Mute"))], "The device stores this. Before the first change Device Center keeps a copy of what its keys do, and you can put that back on the page of the device.")}`;
      case "eq": return `${head("Podcasts")}<div class="chk-actions">${go("run", "Put on", "primary")}${go("list", "Delete…", "")}</div>${grp("Studio Cans", [line("Equalizer", "", val("Speech"))])}`;
      case "new": return make(""); case "newread": return make("reading"); case "newtaken": return make("taken"); case "newnone": return make("nothing");
      case "choose": return imported("choose"); case "nofile": return imported("none"); case "import": return imported("ok"); case "importbad": return imported("bad");
      default: return list();
    }
  };
  const V = f => ({ view: "scenes", f: { scn: f } });
  const states = {
    "sc-settings": ["The row in Settings", { view: "settings", f: { scn: "row" } }], "sc-home": ["Home: the scenes", { view: "home", f: { scn: "home" } }],
    "sc-home-run": ["Home: putting one on", { view: "home", f: { scn: "homerun" } }], "sc-home-part": ["Home: not all set", { view: "home", f: { scn: "homepart" } }],
    "sc-empty": ["None yet", V("empty")], "sc-list": ["The list", V("list")], "sc-run": ["Putting on", V("run")], "sc-done": ["All set", V("done")], "sc-part": ["One not confirmed", V("part")], "sc-away": ["A device is away", V("away")],
    "sc-one": ["A scene", V("one")], "sc-one-part": ["A scene, one not confirmed", V("onepart")], "sc-delete": ["Delete?", V("del")], "sc-keys": ["Keys", V("keys")], "sc-eq": ["Equalizer", V("eq")], "sc-shortcut": ["A scene with a shortcut", V("keysset")],
    "sc-new": ["New scene", V("new")], "sc-new-reading": ["New scene, still reading", V("newread")], "sc-new-taken": ["New scene, the name is taken", V("newtaken")], "sc-new-none": ["New scene, nothing to read", V("newnone")],
    "sc-exported": ["Exported", V("exported")], "sc-notexported": ["Could not be exported", V("notexported")], "sc-import-choose": ["Import: which file", V("choose")], "sc-import-none": ["Import: no file yet", V("nofile")], "sc-import": ["Import: what is in the file", V("import")], "sc-import-bad": ["Import: refused", V("importbad")], "sc-imported": ["Imported", V("imported")],
    "sc-program": ["Switching by program is on", V("progon")], "sc-program-nolists": ["On, and no scene has a program", V("nolists")], "sc-program-on": ["A scene while it is on", V("follows")], "sc-program-gnome": ["Not possible on GNOME with Wayland", V("gnome")], "sc-program-none": ["A scene without programs", V("noprog")], "sc-program-pick": ["Adding a program", V("pick")], "sc-one-gnome": ["A scene on GNOME with Wayland", V("onegnome")],
    "sc-tray": ["The tray menu", { view: "home", f: { scn: "home", tray: "menu" } }], "sc-toast": ["Put on from the tray: all set", { view: "home", f: { scn: "home", toast: "scene" } }], "sc-toast-part": ["Put on from the tray: not all set", { view: "home", f: { scn: "home", toast: "scenepart" } }]
  };
  const inOne = () => ["one", "del", "pick", "noprog", "follows", "onegnome", "keysset", "onepart", "keys", "eq", "new", "newread", "newtaken", "newnone", "choose", "nofile", "import", "importbad"].includes(at());
  return {
    on: () => !!at(), open: () => S.view === "scenes", page,
    bar: () => `<button class="back" data-go="home">${I.back}Home</button>${inOne() ? `<button class="back in-up" data-fx="scn::list:">${I.back}<span>Scenes</span></button>` : ""}`,
    settings: () => at() ? grp("Scenes", [`<div class="row noicon link" role="button" tabindex="0" data-go="scenes"><span class="row-main"><span class="row-title">Scenes</span><span class="row-sub">Set several things at once, on one or more devices</span></span>${I.chev}</div>`]) : "",
    /* One quiet card on Home, only when there is a scene. */
    home: () => {
      const k = at(); if (!k || !k.startsWith("home")) return "";
      const busy = k === "homerun", chips = ["Office", "Game"].map(n => `<button class="chip ${busy && n === "Office" ? "pending" : ""}" ${busy ? "disabled" : ""} data-fx="scn:homerun:home:homepart" aria-label="Put on ${n}">${n}</button>`).join("");
      return `<div class="group"><div class="row noicon"><span class="row-main"><span class="row-title">Scenes</span>${k === "homepart" ? `<span class="row-sub">Office: 2 of 3 set. Basilisk V3 Pro did not confirm: DPI now.</span>` : busy ? `<span class="row-sub">Putting on Office: 1 of 3 set…</span>` : ""}</span><span class="chips">${chips}</span></div></div>`;
    },
    menu: () => at() ? `<hr><div class="h" role="menuitem" aria-disabled="true" style="opacity:.55">Scenes</div><div role="menuitem">Office</div><div role="menuitem">Game</div>` : "",
    toasts: () => ({ scene: [I.info, "var(--accent)", "Office: 3 of 3 set", "Confirmed by the devices."], scenepart: [I.warn, "var(--orange)", "Office: 2 of 3 set", "Basilisk V3 Pro did not confirm: DPI now."] }),
    scenes: { "Scenes": states }
  };
})();
