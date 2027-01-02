/* Actions: a mouse button or key opens something, types a text, presses keys or puts a scene on. The pages under Settings, the kind "Actions" on
   the page of what each button does, the tray's line and the notifications. Loaded before the main script of index.html, which calls it only while a
   state of this file is open, so every approved state is as before. Notes: NOTES.md, "Actions". Names and values are made up. */
const ACN = (() => {
  const at = () => FX() && S.f && S.f.acn;
  const esc = t => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
  const go = (k, label, cls = "small", aria, off) => `<button class="btn ${cls}" data-fx="acn::${k}:" ${aria ? `aria-label="${aria}"` : ""} ${off ? "disabled" : ""}>${label}</button>`;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="acn::${o.to}:"` : ""}><span class="row-main"><span class="row-title ${o.dim ? "scn-dim" : ""}">${title}</span>${sub ? `<span class="row-sub ${o.err ? "scn-err" : ""}">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const val = t => `<span class="row-value">${t}</span>`, dash = val("—");
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const lead = t => `<p class="chk-lead">${t}</p>`;
  const acts = (...b) => `<div class="chk-actions">${b.join("")}</div>`;
  const spin = t => `<div class="status-line" role="status"><span class="spin-s"></span><span>${t}</span></div>`;
  const banner = (cls, bold, rest, right) => `<div class="banner ${cls}" role="status">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest || ""}</span>${right || ""}</div>`;
  const tick = (on, name) => `<button class="switch ${on ? "on" : ""}" role="switch" aria-checked="${on}" aria-label="${name}" data-toggle="acn"></button>`;
  const seg = (all, on, name, to) => `<span class="seg wrap" role="group" aria-label="${name}">${all.map((t, i) => `<button class="${i === on ? "on" : ""}" aria-pressed="${i === on}" ${i === on ? "" : `data-fx="acn::${to[i]}:"`}>${t}</button>`).join("")}</span>`;
  const field = (label, value, o = {}) => `<div class="row noicon"><span class="row-main"><span class="row-title">${label}</span>${o.sub && !o.err ? `<span class="row-sub">${o.sub}</span>` : ""}</span><input class="scn-name acn-in" value="${esc(value)}" aria-label="${o.aria || label}">${o.right || ""}</div>${o.sub && o.err ? wrong(o.sub) : ""}`;
  const careful = t => `<div class="status-line warn">${t} In a terminal, that runs what stands before it as a command.</div>`;
  const NEWLINE = careful("It has a new line, which presses Enter."), ENTER = careful("It presses Enter."), LIKEENTER = `<div class="status-line warn">It presses Ctrl + M or Ctrl + J, which a terminal takes for Enter: that runs what stands before it as a command.</div>`;
  const wrong = t => `<div class="status-line err" role="status">${t}</div>`;
  const step = (value, name, less, more) => `<span class="acn-step"><button class="btn small" aria-label="${name}: less" ${less ? "" : "disabled"}>−</button><span class="row-value">${value}</span><button class="btn small" aria-label="${name}: more" ${more ? "" : "disabled"}>+</button></span>`;
  const keys = t => `<span class="f-keys">${t.split(" ").map(c => `<kbd>${c}</kbd>`).join("")}</span>`;

  /* ---- Words ---- */
  const RUNS = "An action works only while Device Center is running. When it is not, the button does nothing.";
  const FRONT = "Text and keys go to the window that is in front when you press the button.";
  const PLAIN = "What you write in an action is kept as plain text on this computer. Anyone who can open your files can read it, so do not put a password in it.";
  const WHY = {
    shortcut: "Not possible on this desktop: it does not let apps have keys of their own.",
    install: "Not possible with this copy of Device Center: the desktop gives keys only to apps that are installed. Install the package for your system.",
    typing: "Not possible on this desktop: it does not let apps type.",
    model: "The buttons of this mouse can't be changed here, so they can't have an action."
  };

  /* ---- The list ---- */
  const LIST = [["Open Files", "Opens Files", "Thumb button of Basilisk V3 Pro", true], ["Sign-off", "Types a text of 44 letters", "Wheel tilt left of Basilisk V3 Pro", true], ["Copy and paste", "Presses 3 keys, 2 times", "No button has it yet", true], ["Office", "Puts the scene Office on", "No button has it yet", false]];
  const typing = k => ({
    ask: grp("Typing", [line("Allow typing", "Your desktop opens a window called Remote Desktop. It does not say that Device Center asks. Turn on Allow Remote Interaction, leave Remember This Selection on, and click Share. Device Center uses it only to type while an action plays, and never sees your screen.", go("typewait", "Allow…"))]),
    wait: grp("Typing", [line("Allow typing", "The window called Remote Desktop comes from Device Center, although it does not say so. Turn on Allow Remote Interaction, leave Remember This Selection on, and click Share."), spin("Waiting for your desktop…")]),
    no: grp("Typing", [line("Allow typing", "Your desktop did not allow it, so no action can type or press keys.", go("typewait", "Ask again…"), { err: true })]),
    ok: grp("Typing", [line("Allow typing", "Device Center types only while an action plays. Your desktop shows its sharing sign then. Take back stops an action that types and deletes the permission file of Device Center; it changes nothing else on your computer.", `<span class="row-actions">${val("Allowed")}${go("typeask", "Take back")}</span>`)]),
    mouse: grp("Typing", [line("Allow typing", "Device Center types only while an action plays. Your desktop shows its sharing sign then. Take back stops an action that types and deletes the permission file of Device Center; it changes nothing else on your computer.", `<span class="row-actions">${val("Allowed")}${go("typeask", "Take back")}</span>`), line("Allow using the mouse", "Your desktop asks for this by itself, in the same window called Remote Desktop. Turn on Allow Remote Interaction, leave Remember This Selection on, and click Share. Device Center uses it only while an action plays, and never sees your screen.", go("typewait", "Allow…"))]),
    mac: grp("Typing", [line("Allow typing", "macOS lets an app type only when you allow it: System Settings, Privacy & Security, Accessibility, Device Center. Actions that open something work without it.", go("list", "Open settings…"))]),
    os: grp("Typing", [line("Typing and pressing keys", WHY.typing + " Actions that open something or put a scene on work.", dash)])
  })[k];
  const file = () => grp("File", [line("Export", "All actions in one text file. It holds your texts, and the programs with what they are started with. Read it before you give it to someone.", go("exported", "Export")), line("Import", "Shows all of a file first. Imported actions are off until you turn them on.", go("choose", "Choose file…"))]);
  const list = (said, o = {}) => `${head("Actions")}${said || ""}
    ${lead("An action opens something, types a text, presses keys, puts a scene on or uses the mouse. You give it to a button of a mouse or a key of a keyboard.")}
    <div class="group">${(o.all || LIST).map(([n, what, where, on]) => line(n, `${what} · ${where}`, tick(on, n), { to: "one" })).join("")}</div>
    ${acts(go("new", "New action", "primary"))}
    ${typing(o.typing || "ok")}${file()}<p class="footnote">${RUNS} ${FRONT} ${PLAIN}</p>`;
  const OFFS = LIST.slice(0, 2).concat([["Status report", "Opens the program C:\\Tools\\report.exe", "No button has it yet", false], ["Greeting", "Types a text of 12 letters", "No button has it yet", false]]);

  /* ---- One action ---- */
  const TEXT = "Kind regards,\nPriya\nTrail Shop, support team", MARKED = TEXT.replace(/\n/g, "↵\n"), TYPED = "44 letters, presses Enter 2 times";
  const ISRUN = `<div class="status-line warn">This file is a program: opening it runs it.</div>`;
  const what = () => ({
    open: grp("What it does", [line("Opens Files", "One of the installed programs: org.gnome.Nautilus.desktop", "")]),
    text: grp("What it does", [line("Types a text", TYPED, go("oneshown", "Show"))]),
    shown: grp("What it does", [line("Types a text", TYPED, go("onetext", "Hide")), `<div class="chk-text">${MARKED}</div>`, NEWLINE]),
    fileprog: grp("What it does", [line("Opens the program", "C:\\Program Files\\Example Company\\Command Line Tools\\Version 12\\bin\\fetch-and-run.exe", ""), line("Started with", `<span style="overflow-wrap:anywhere">--from=https://example.org/${"a-very-long-path/".repeat(12)}a.ps1</span>`, ""), line("Started with", "--quiet", "")], "Each line is handed over as it is. No command line reads it."),
    filetext: grp("What it does", [line("Types a text", "21 letters, presses Enter 2 times", ""), `<div class="chk-text">cd /srv[special space]files↵\n[Tab]ls -l↵</div>`, NEWLINE]),
    fileruns: grp("What it does", [line("Opens the file", "C:\\Users\\priya\\Downloads\\photo.jpg.vbs", ""), ISRUN]),
    keys: grp("What it does", [line("1", "Then waits 0.05 s", keys("Ctrl C")), line("2", "Then waits 0.2 s", keys("Alt Tab")), line("3", "Then waits 0.05 s", keys("Ctrl V")), line("Repeats", "", val("2 times"))], "Keys are the places on a US keyboard."),
    keysenter: grp("What it does", [line("1", "Then waits 0.05 s", keys("L")), line("2", "Then waits 0.05 s", keys("S")), line("3", "Then waits 0.05 s", keys("Ctrl M")), line("Repeats", "", val("1 time")), LIKEENTER], "Keys are the places on a US keyboard."),
    scene: grp("What it does", [line("Puts a scene on", "", val("Office"))])
  });
  const where = () => ({
    lost: grp("Where it is", [line("Thumb button", "Basilisk V3 Pro sends the key F16 for it, and your desktop does not give it to Device Center", "", { to: "one" })]),
    text: grp("Where it is", [line("Wheel tilt left", "Basilisk V3 Pro sends the key F17 for it", "", { to: "one" })], "To give it to another button, open the page of a mouse or keyboard, choose the button there, then Actions."),
    one: grp("Where it is", [line("Thumb button", "Basilisk V3 Pro sends the key F16 for it", "", { to: "one" })], "To give it to another button, open the page of a mouse or keyboard, choose the button there, then Actions."),
    away: grp("Where it is", [line("Thumb button", "Basilisk V3 Pro sends the key F16 for it. Last read: yesterday, 19:05", "", { to: "one" })], "To give it to another button, open the page of a mouse or keyboard, choose the button there, then Actions."),
    another: grp("Where it is", [line("Thumb button", "Basilisk V3 Pro sends the key F16 for it. Last read: yesterday, 19:05. It is not the one that is connected now, but another one of this model", "", { to: "one" })], "To give it to another button, open the page of a mouse or keyboard, choose the button there, then Actions."),
    none: grp("Where it is", [line("No button has it yet", "To give it one, open the page of a mouse or keyboard, choose a button there, then Actions.", "")])
  });
  const one = (name, k, o = {}) => `${head(name)}${o.said || ""}
    ${o.play || acts(go(o.can === false ? "one" : "trying", "Try it", "primary", "", o.can === false), go("edit", "Edit", ""), o.del ? "" : go("del", "Delete…", ""))}
    ${o.del ? `<div class="group" style="margin-top:14px">${line(`Delete ${name}?`, o.del, "")}<div class="row noicon"><span class="row-main"></span><span class="row-actions">${go("one", "Keep")}${go("list", "Delete only")}${go("delback", "Put the original back and delete")}</span></div></div>` : ""}
    <div class="group" style="margin-top:14px">${line("On", o.unread ? "It came from a file and is off. Read all of it below before you turn it on." : o.on === false ? "It is off: its button does nothing. Turn it on to try it." : o.nokeys ? "Its button does nothing: this desktop gives Device Center no key for it." : o.notsaid ? "Your desktop has not said yet whether its button works." : o.where === "away" || o.where === "another" ? "Its button works, if the device still does what it did when it was last read." : o.where === "lost" ? "Its button does nothing now." : o.where === "none" ? "No button has it yet." : o.can === false ? "It can't type here, so its button does nothing." : "Its button works.", tick(o.on !== false, "On"))}</div>
    ${what()[k]}${where()[o.where || (k === "text" || k === "shown" ? "text" : "one")]}<p class="footnote">${RUNS}${k === "text" || k === "shown" ? ` ${FRONT} ${PLAIN}` : k === "keys" ? " " + FRONT : ""}${o.admin ? " Windows does not let it type into a program that runs as administrator." : ""}</p>`;
  const count = n => `<div class="group acn-count" style="margin-top:14px"><b>${n}</b><span class="acn-grow">Go to the window it is meant for, and click where it should type.</span>${go("stopped", "Stop")}</div>`;
  const stop = t => `<div class="group" style="margin-top:14px"><div class="status-line" role="status"><span class="spin-s"></span><span class="acn-grow">${t}</span>${go("stopped", "Stop")}</div></div>`;

  /* ---- Making one ---- */
  const KINDS = ["Open", "Type a text", "Press keys", "Put a scene on", "Use the mouse"], TO = ["new", "newtext", "newkeys", "newscene", "newmouse"];
  const OPENS = ["Program", "File", "Web address"], TO2 = ["new", "newfile", "newweb"];
  const make = (name, kind, body, o = {}) => `${head(o.title || "New action")}
    <div class="group">${field("Name", name, { sub: o.taken ? "There is an action called Open Files already." : "", err: true })}<div class="row noicon"><span class="row-main"><span class="row-title">What it does</span></span>${seg(KINDS, kind, "What it does", TO)}</div></div>
    ${body}${o.why ? `<p class="footnote">${o.why}</p>` : ""}${acts(go("one", "Save", "primary", "", o.no), go("list", "Cancel", ""))}`;
  const opens = (i, rows, note) => grp("Open", [`<div class="row noicon"><span class="row-main"><span class="row-title">What to open</span></span>${seg(OPENS, i, "What to open", TO2)}</div>`, ...rows], note);
  const rm = n => `<button class="btn small" aria-label="Remove: ${n}">Remove</button>`;
  const APPS = [["Calculator"], ["Files", "org.gnome.Nautilus.desktop"], ["Files", "org.kde.dolphin.desktop"], ["Firefox"], ["GIMP"], ["LibreOffice Calc"], ["LibreOffice Writer"], ["Settings"], ["Text Editor"], ["Videos"], ["Weather"]];
  const fields = bad => [field("Program", bad ? "nautlus" : "nautilus", bad ? { sub: "There is no such program on this computer.", err: true } : { sub: "Its name or full path. You can also drop it on this page." }), field("Started with", "--new-window", { right: rm("--new-window") }), line("Add something to start it with", "", go("newother", "Add"))];
  const program = bad => opens(0, [line("Installed programs", "Choose one from the list", go("new", "Show the list")), ...fields(bad)], "Each line is handed over as it is, also with spaces in it. No command line reads it, so signs like ; | and $ do nothing special.");
  const programs = (find, on, why) => why ? opens(0, [line("Installed programs", why, dash), ...fields()], "Each line is handed over as it is. No command line reads it.") : opens(0, [
    `<div class="row noicon"><input class="scn-name acn-find" value="${find}" placeholder="Search the installed programs" aria-label="Search the installed programs"></div>`,
    find ? line(`No program has "${find}" in its name`, "It may have another name here, or no entry among the installed programs.", "") : `<div class="acn-list" role="group" aria-label="Installed programs">${APPS.map(([n, e], i) => `<button class="acn-prog" aria-pressed="${i === on}" data-fx="acn::new:"><span>${n}${e ? ` <span class="scn-dim acn-entry">${e}</span>` : ""}</span>${i === on ? "<b>✓</b>" : ""}</button>`).join("")}</div>`,
    line("Another program…", "By its name or path, with what it is started with", "", { to: "newother" })]);
  const text = o => grp("Text", [`<div class="acn-area"><textarea class="acn-text" aria-label="Text" rows="6">${o.full ? "A text that is too long " + "and longer ".repeat(30) : TEXT}</textarea></div>`, o.full ? wrong("Too long: 2,310 of 2,000 letters. Make it shorter.") : `<div class="status-line">44 of 2,000 letters</div>`, o.full ? "" : NEWLINE], `${FRONT} ${PLAIN}`);
  const TERM = [["L", "0.05 s"], ["S", "0.05 s"], ["Enter", "0.05 s"]];
  const STEPS = [["Ctrl C", "0.05 s"], ["Alt Tab", "0.2 s"], ["Ctrl V", "0.05 s"]];
  const press = o => grp("Keys", [
    o.rec ? `<div class="status-line acn-rec" role="status"><i></i><span class="acn-grow"><b>Recording.</b> Press the keys now. Only this window hears them.</span>${go("newkeys", "Stop recording")}</div>` : line(o.none ? "Record the keys" : "Record them again", "You press them in this window. Nothing is heard outside it, and nothing before you click.", go("record", "Record")),
    ...(o.none ? [] : (o.enter ? TERM : STEPS).slice(0, o.rec ? 2 : 3).map(([k, w], i) => `<div class="row noicon"><span class="row-main">${keys(k)}</span><span class="row-value scn-dim">then wait</span>${o.rec ? val(w) : step(w, `Wait after ${k}`, true, true) + rm(k)}</div>`)),
    o.none || o.rec ? "" : `<div class="row noicon"><span class="row-main"><span class="row-title">How many times</span></span>${step("2", "How many times", true, true)}</div>`,
    o.full ? wrong("Too long: this takes 41 s. An action can last 30 s at most.") : "", o.enter ? ENTER : ""], o.rec ? "Escape, Tab and Enter are recorded too. To end, click Stop recording or go to another window." : `Each key is pressed and let go. At most 100 keys. They are the places on a US keyboard. ${PLAIN}`);
  /* Approved 2026-12-29 by the coordinator, under the owner's delegation: a click, turning the wheel, a move of the pointer. */
  const DOES = ["Click", "Turn the wheel", "Move the pointer"], TO3 = ["newmouse", "newwheel", "newmove"];
  const WHERE_CLICK = "It clicks where the pointer is at that moment. What is there gets the click, as if you did it.";
  const pointer = (i, rows, note) => grp("The mouse", [`<div class="row noicon"><span class="row-main"><span class="row-title">What to do</span></span>${seg(DOES, i, "What to do", TO3)}</div>`, ...rows], note);
  const times = n => `<div class="row noicon"><span class="row-main"><span class="row-title">How many times</span></span>${step(n, "How many times", true, true)}</div>`;
  const mouse = k => ({
    click: pointer(0, [`<div class="row noicon"><span class="row-main"><span class="row-title">Which button</span></span>${seg(["Left", "Middle", "Right"], 0, "Which button", Array(3).fill("newmouse"))}</div>`, times("2")], WHERE_CLICK),
    wheel: pointer(1, [`<div class="row noicon"><span class="row-main"><span class="row-title">Which way</span></span>${seg(["Up", "Down", "Left", "Right"], 1, "Which way", Array(4).fill("newwheel"))}</div>`, times("5")], "What is under the pointer scrolls."),
    move: pointer(2, [`<div class="row noicon"><span class="row-main"><span class="row-title">To the right</span><span class="row-sub">A minus is to the left</span></span>${step("120", "To the right", true, true)}</div>`, `<div class="row noicon"><span class="row-main"><span class="row-title">Down</span><span class="row-sub">A minus is up</span></span>${step("0", "Down", true, true)}</div>`], "From where the pointer is. Your system can make the way longer or shorter.")
  })[k];
  const scene = none => grp("Scene", [none ? line("No scenes yet", "Make one under Settings, Scenes.", dash) : `<div class="f-pick" style="padding-top:14px"><span class="chips"><button class="chip" aria-pressed="true">Office</button><button class="chip" aria-pressed="false">Game</button></span></div>`]);

  /* ---- Import ---- */
  const imported = k => ({
    choose: `${head("Import")}${lead("These files are in your Downloads folder. You can also drop another one on this page.")}<div class="group">${line("device-center-actions-2026-12-25.json", "", "", { to: "import" })}</div>${acts(go("choose", "Look again", ""), go("list", "Cancel", ""))}`,
    none: `${head("Import")}${lead("Put the file into your Downloads folder, or drop it on this page. Its name starts with device-center-actions.")}${acts(go("choose", "Look again", ""), go("list", "Cancel", ""))}`,
    ok: `${head("Import")}${banner("warn", "Read all of it first.", "An action can start any program and type anything, as if you did it. Import only what you understand, from someone you trust.")}
      ${grp("Status report", [line("Import this one", "New", tick(true, "Import Status report")), `<div class="chk-text">Opens the program: C:\\Tools\\report.exe\nStarted with: --send\nStarted with: all the files</div>`])}
      ${grp("Greeting", [line("Import this one", "New", tick(true, "Import Greeting")), `<div class="chk-text">Types 12 letters:\nHello there!</div>`])}
      ${grp("Sign-off", [line("Import this one", "There is one of this name. This one will be called Sign-off 2.", tick(false, "Import Sign-off")), `<div class="chk-text">Presses 2 keys, 1 time:\nLeft Win + R, then waits 0.5 s\nEnter, then waits 0.05 s</div>`, ENTER])}
      <p class="footnote">Imported actions are off. Turn each one on yourself. No button gets one by itself.</p>${acts(go("imported", "Import 2", "primary"), go("list", "Cancel", ""))}`,
    bad: `${head("Import")}${banner("warn", "This file was not imported.", "Its action 3 lasts longer than 30 seconds.")}${lead("Nothing was changed. A file is taken whole or not at all.")}${acts(go("choose", "Choose another file…", "primary"), go("list", "Back to Actions", ""))}`
  })[k];

  const page = () => {
    const k = at();
    switch (k) {
      case "empty": return `${head("Actions")}${lead("An action opens something, types a text, presses keys, puts a scene on or uses the mouse. You give it to a button of a mouse or a key of a keyboard.")}${acts(go("new", "New action", "primary"))}${typing("ask")}${file()}<p class="footnote">${RUNS} ${PLAIN}</p>`;
      case "list": return list(); case "typeask": return list("", { typing: "ask" }); case "typewait": return list("", { typing: "wait" }); case "typeno": return list("", { typing: "no" }); case "typemouse": return list("", { typing: "mouse" }); case "typemac": return list("", { typing: "mac" }); case "typeos": return list("", { typing: "os" });
      case "os": return `${head("Actions")}${banner("warn", "A button can't have an action here.", WHY.shortcut)}${lead("You can still make actions and start them yourself, with Try it or with dcx action run.")}<div class="group">${line("Open Files", "Opens Files", tick(true, "Open Files"), { to: "one" })}</div>${acts(go("new", "New action", "primary"))}${file()}`;
      case "install": return `${head("Actions")}${banner("warn", "A button can't have an action here.", WHY.install)}${lead("You can still make actions and start them yourself, with Try it or with dcx action run.")}${acts(go("new", "New action", "primary"))}${file()}`;
      case "newmouse": return make("Double click", 4, mouse("click")); case "newwheel": return make("Scroll down", 4, mouse("wheel")); case "newmove": return make("Nudge", 4, mouse("move"));
      case "failed": return `${head("Actions")}${banner("warn", "Your actions could not be read.", "The file is left as it is, and nothing is written over it. Actions are off until it can be read.")}`;
      case "exported": return list(banner("info", "Saved in your Downloads folder", "as device-center-actions-2026-12-25.json. It holds your texts, and the programs with what they are started with."));
      case "notexported": return list(banner("warn", "The file could not be saved", "in your Downloads folder."));
      case "imported": return list(banner("info", "2 imported.", "They are off. Turn each one on when you want it."), { all: OFFS });
      case "one": return one("Open Files", "open"); case "onetext": return one("Sign-off", "text"); case "oneshown": return one("Sign-off", "shown"); case "onekeys": return one("Copy and paste", "keys", { where: "none", admin: true }); case "keysenter": return one("List", "keysenter", { where: "none" }); case "onescene": return one("Office", "scene", { where: "none", on: false, can: false });
      case "del": return one("Open Files", "open", { del: "One button has it, as last read: the thumb button of Basilisk V3 Pro. Without the action it sends a key that does nothing, until its original is put back." });
      case "delback": return one("Open Files", "open", { play: `<div class="group" style="margin-top:14px">${spin("Waiting for Basilisk V3 Pro to confirm the original of the thumb button. Then Open Files is deleted.")}</div>` });
      case "delno": return one("Open Files", "open", { said: banner("warn", "Open Files was not deleted.", "Basilisk V3 Pro did not confirm the original of the thumb button.") });
      case "delunstored": return one("Open Files", "open", { said: banner("warn", "Open Files was not deleted.", "Basilisk V3 Pro: It works now. The mouse did not say that it stored it, so it may be gone after you unplug the mouse or switch it off.") });
      case "nokey": return one("Open Files", "open", { where: "lost", said: banner("warn", "Its button does nothing now.", "The key was taken away or changed in the settings of your desktop.", go("nokeywait", "Ask for it again…")) });
      case "fileprog": case "filetext": case "fileruns": return one("From a file", at(), { on: false, unread: true, where: "none", can: false });
      case "away": return one("Open Files", "open", { where: "away" });
      case "another": return one("Open Files", "open", { where: "another" });
      case "nokeys": return one("Open Files", "open", { nokeys: true });
      case "notsaid": return one("Open Files", "open", { notsaid: true });
      case "keyused": return one("Open Files", "open", { where: "lost", said: banner("warn", "Its button does nothing now.", "Another program has its key. Close that program and ask again, or give the action to the button again: it then gets another key.", go("nokeywait", "Ask for it again…")) });
      case "nokeywait": return one("Open Files", "open", { where: "lost", play: `<div class="group" style="margin-top:14px">${spin("Waiting for your desktop. Click Add in its window, or set the key on its page of shortcuts.")}</div>` });
      case "notry": return one("Sign-off", "text", { can: false, said: banner("warn", "Your system has not allowed typing yet.", "More is on the page of the actions.", go("typeask", "Go there")) });
      case "trying": return one("Sign-off", "text", { play: count(3) }); case "trying1": return one("Sign-off", "text", { play: count(1) });
      case "playing": return one("Sign-off", "text", { play: stop("Typing…") });
      case "held": return one("Sign-off", "text", { play: stop("Waiting: let go of Shift, Ctrl, Alt and Win first.") });
      case "done": return one("Sign-off", "text", { said: banner("info", "Typed.", "All 44 letters were handed to your system.") });
      case "opened": return one("Open Files", "open", { said: banner("info", "Started.", "") });
      case "stopped": return one("Sign-off", "text", { said: banner("info", "Stopped.", "17 of 44 letters were typed.") });
      case "layout": return one("Sign-off", "text", { said: banner("warn", "Nothing was typed.", "The keyboard layout in use does not have every letter of this text. Change the text or the layout.") });
      case "gone": return one("Open Files", "open", { said: banner("warn", "Not started.", "There is no such program on this computer.") });
      case "new": return make("Open Files", 0, programs("", 1)); case "newnone": return make("", 0, programs("photoshop"), { no: true, why: "To save it, choose a program." }); case "newnolist": return make("Open Files", 0, programs("", "", "This system did not give Device Center a list of the installed programs. Write the program here instead.")); case "newother": return make("Open Files", 0, program()); case "newfile": return make("Shopping list", 0, opens(1, [field("File", "/home/priya/Documents/shopping.ods", { sub: "Its full path. You can also drop it on this page.", right: go("newfile", "Choose…") })], "It opens in the program your system uses for such files."));
      case "newweb": return make("Weather", 0, opens(2, [field("Web address", "https://example.org/weather", { sub: "It starts with https:, http: or mailto:" })], "It opens in your browser."));
      case "newbad": return make("Open Files", 0, program(true), { no: true }); case "newtaken": return make("Open Files", 0, program(), { taken: true, no: true });
      case "newtext": return make("Sign-off", 1, text({})); case "newlong": return make("Sign-off", 1, text({ full: true }), { no: true });
      case "newkeys": return make("Copy and paste", 2, press({})); case "newenter": return make("List", 2, press({ enter: true })); case "newnokeys": return make("Copy and paste", 2, press({ none: true }), { no: true, why: "To save it, record the keys." }); case "record": return make("Copy and paste", 2, press({ rec: true }), { no: true, why: "Stop recording first, then you can save it." }); case "newtoolong": return make("Copy and paste", 2, press({ full: true }), { no: true });
      case "newscene": return make("Office", 3, scene()); case "newnoscene": return make("Office", 3, scene(true), { no: true, why: "To save it, choose a scene." });
      case "edit": return make("Open Files", 0, programs("", 1), { title: "Open Files" });
      case "choose": return imported("choose"); case "nofile": return imported("none"); case "import": return imported("ok"); case "importbad": return imported("bad");
      default: return list();
    }
  };

  /* ---- On the page of what each button does: the kind "Actions" ---- */
  const btn = () => { const k = at(); return k && k.startsWith("b-") ? k.slice(2) : ""; };
  const HAS = ["has", "moved", "off", "gone", "old"];
  const WAITS = { looks: "Looking which keys are in use…", desktop: "Waiting for your desktop. Click Add in its window; the key there is for this action.", saves: "Saving the action…", next: "Waiting until the device has taken the change before…" };
  const button = {
    on: () => !!btn(),
    /* The mouse stores macros too: only in the scene where the button plays one. */
    macro: () => btn() === "macro",
    /* What the chosen button does now, in place of the key. */
    now: () => ({ macro: "the macro Copy and paste", has: "the action Open Files", moved: "the action Open Files", off: "the action Open Files, which is off", gone: "F17, an action that was deleted", old: "F16, the old key of Open Files" })[btn()],
    /* The same in the list of the buttons. */
    cell: does => btn() === "macro" && does === "Plays a macro" ? "Copy and paste" : does !== "F16" ? does : btn() === "gone" ? "F17" : btn() === "old" ? "F16" : "Open Files",
    body: () => {
      const k = btn(), names = LIST.map(l => l[0]);
      const no = { nosystem: WHY.shortcut, noinstall: WHY.install }[k]; if (no) return `<div class="f-pick acn-why">${line("No action can be chosen", no, dash)}</div>`;
      const wait = k in WAITS || k === "device", chips = names.map(n => `<button class="chip ${wait && n === "Open Files" ? "pending" : ""}" aria-pressed="${HAS.slice(0, 3).includes(k) && n === "Open Files"}" ${wait ? "disabled" : ""} data-fx="acn::b-desktop:" aria-label="Thumb button: the action ${n}">${n}</button>`).join("");
      return `<p class="acn-by">Done by Device Center, while it runs</p>${k === "macro" ? `<p class="acn-by">It plays the macro Copy and paste now. An action takes its place; the macro stays in the mouse.</p>` : ""}${k === "made" ? line("Weather is ready", "Click it below to give it to this button.", "") : ""}<div class="f-pick"><span class="chips">${k === "made" ? `<button class="chip" aria-pressed="false" data-fx="acn::b-desktop:">Weather</button>` : ""}${chips}<button class="chip" aria-pressed="false" ${wait ? "disabled" : ""} data-fx="acn::new:">New action…</button></span></div>
        ${k === "has" || k === "moved" ? line("Open Files", "Opens Files", `<span class="row-actions">${go("trying", "Try it")}${go("one", "Open…")}</span>`) : ""}${k === "moved" ? `<div class="status-line warn">Another program uses the key F16 now, so Open Files has F17. A button that still sends F16 does not do it any more.</div>` : ""}${k === "off" ? line("Open Files is off", "The button does nothing until you turn it on.", go("b-has", "Turn on")) : ""}${k === "old" ? line("It does not do Open Files any more", "Another program uses this key now. Choose Open Files again to give the button its new key.", "") : ""}${k === "gone" ? line("It does nothing now", "Choose another action, or put the original back.", "") : ""}`;
    },
    line: () => ({ ...Object.fromEntries(Object.entries(WAITS).map(([k, t]) => [k, `<div class="status-line" role="status"><span class="spin-s"></span><span class="acn-grow">${t}</span>${go("b-pick", "Cancel")}</div>`])), notsaved: ferr("Your actions could not be saved on this computer, so nothing was changed on the device.", "acn::b-desktop:"), device: fwait("Waiting for Basilisk V3 Pro to confirm Thumb button as the action Open Files…"),
      refused: ferr("Your desktop did not give Device Center the key, so nothing was changed on the device.", "acn::b-desktop:"), failed: ferr("Basilisk V3 Pro did not confirm Thumb button as the action Open Files. Still changes the DPI.", "acn::b-device:"), full: `<div class="status-line err" role="status">All keys for actions are in use. Delete an action that no button needs.</div>` })[btn()] || "",
    foot: () => `The device stores a key that no usual keyboard has, and Device Center does the action when that key comes. It hears no other key. ${RUNS} On another computer the button does nothing.`
  };

  const V = f => ({ view: "actions", f: { acn: f } }), B = f => ({ view: "device", dev: "inmouse", sub: "in-map", f: { bat: "bat-inputs", "in.dev": "inmouse", "in.key": "thumb", "in.cat": "acts", ...(HAS.includes(f) ? { "inmouse.map": "thumb=F16" } : f === "macro" ? { "inmouse.map": "thumb=Plays a macro" } : {}), acn: "b-" + f } });
  const states = {
    "The pages": { "ac-settings": ["The row in Settings", { view: "settings", f: { acn: "row" } }], "ac-empty": ["None yet", V("empty")], "ac-list": ["The list", V("list")],
      "ac-type-ask": ["Typing is not allowed yet (GNOME, KDE)", V("typeask")], "ac-type-wait": ["The desktop is asking", V("typewait")], "ac-type-no": ["The desktop did not allow it", V("typeno")], "ac-type-mouse": ["Typing is allowed, the mouse not yet (an action uses it)", V("typemouse")], "ac-type-mac": ["Typing on a Mac", V("typemac")], "ac-type-os": ["No typing on this desktop", V("typeos")],
      "ac-os": ["No keys for apps on this desktop", V("os")], "ac-install": ["A copy that is not installed", V("install")], "ac-failed": ["The file cannot be read", V("failed")] },
    "One action": { "ac-one": ["Opens a program", V("one")], "ac-one-text": ["Types a text", V("onetext")], "ac-one-shown": ["Types a text, shown", V("oneshown")], "ac-one-keys": ["Presses keys (Windows)", V("onekeys")], "ac-one-keys-enter": ["Presses keys a terminal takes for Enter", V("keysenter")], "ac-one-scene": ["Puts a scene on, off", V("onescene")], "ac-delete-unstored": ["Not deleted: the put back was not stored", V("delunstored")], "ac-delete": ["Delete?", V("del")], "ac-delete-back": ["Putting the original back first", V("delback")], "ac-delete-no": ["The original was not confirmed", V("delno")], "ac-nokey": ["The desktop took its key away", V("nokey")], "ac-nokey-wait": ["Asking for its key again", V("nokeywait")], "ac-key-used": ["Another program has its key (Windows, Mac)", V("keyused")], "ac-file-program": ["From a file: a program, whole", V("fileprog")], "ac-file-text": ["From a file: a text", V("filetext")], "ac-file-runs": ["From a file: a file that is a program", V("fileruns")], "ac-away": ["Its mouse is away", V("away")], "ac-another": ["The other of two mice is away", V("another")], "ac-no-keys": ["This desktop gives no keys", V("nokeys")], "ac-not-said": ["The desktop has not answered yet", V("notsaid")],
      "ac-try": ["Try it: 3 seconds", V("trying")], "ac-try-1": ["Try it: 1 second", V("trying1")], "ac-try-held": ["Try it: a key is held", V("held")], "ac-try-play": ["Try it: typing", V("playing")], "ac-try-done": ["Try it: typed", V("done")], "ac-try-opened": ["Try it: started", V("opened")], "ac-try-stopped": ["Try it: stopped", V("stopped")], "ac-try-layout": ["Try it: letters are missing", V("layout")], "ac-try-gone": ["Try it: no such program", V("gone")], "ac-try-no": ["Try it: typing is not allowed", V("notry")] },
    "Making one": { "ac-new": ["Open a program: the list", V("new")], "ac-new-none": ["Nothing found", V("newnone")], "ac-new-nolist": ["The system gives no list", V("newnolist")], "ac-new-other": ["Another program", V("newother")], "ac-new-file": ["Open a file", V("newfile")], "ac-new-web": ["Open a web address", V("newweb")], "ac-new-bad": ["No such program", V("newbad")], "ac-new-taken": ["The name is taken", V("newtaken")], "ac-new-text": ["Type a text", V("newtext")], "ac-new-long": ["The text is too long", V("newlong")],
      "ac-new-nokeys": ["Press keys, none yet", V("newnokeys")], "ac-record": ["Recording", V("record")], "ac-new-keys": ["Press keys", V("newkeys")], "ac-new-enter": ["Press keys with Enter", V("newenter")], "ac-new-toolong": ["It lasts too long", V("newtoolong")], "ac-new-scene": ["Put a scene on", V("newscene")], "ac-new-noscene": ["No scenes yet", V("newnoscene")], "ac-edit": ["Edit", V("edit")] },
    "Use the mouse": { "ac-mouse-click": ["A click", V("newmouse")], "ac-mouse-wheel": ["The wheel", V("newwheel")], "ac-mouse-move": ["The pointer", V("newmove")] },
    "Export and import": { "ac-exported": ["Exported", V("exported")], "ac-notexported": ["Could not be exported", V("notexported")], "ac-import-choose": ["Which file", V("choose")], "ac-import-none": ["No file yet", V("nofile")], "ac-import": ["What is in the file", V("import")], "ac-import-bad": ["Refused", V("importbad")], "ac-imported": ["Taken, all off", V("imported")] },
    "On a button": { "ac-button": ["Choose an action", B("pick")], "ac-button-made": ["Back from making one", B("made")], "ac-button-looks": ["The devices are read first", B("looks")], "ac-button-desktop": ["The desktop is asking", B("desktop")], "ac-button-saves": ["It is written to the disk", B("saves")], "ac-button-not-saved": ["It could not be written", B("notsaved")], "ac-button-next": ["The mouse takes another change", B("next")], "ac-button-moved": ["Another program has its old key (Windows, Mac)", B("moved")], "ac-button-refused": ["The desktop gave no key", B("refused")], "ac-button-wait": ["The mouse has not confirmed", B("device")], "ac-button-failed": ["The mouse did not confirm", B("failed")], "ac-button-has": ["It has one", B("has")], "ac-button-macro": ["It plays a macro of the mouse, which goes", B("macro")], "ac-button-off": ["Its action is off", B("off")], "ac-button-gone": ["Its action was deleted", B("gone")], "ac-button-old": ["It has the old key of an action (Windows, Mac)", B("old")],
      "ac-button-full": ["No key is left", B("full")], "ac-button-os": ["Not on this desktop", B("nosystem")], "ac-button-install": ["A copy that is not installed", B("noinstall")] },
    "Tray and notifications": { "ac-tray": ["The tray menu while one plays", { view: "home", f: { acn: "tray", tray: "menu" } }], "ac-toast": ["It could not be done", { view: "home", f: { acn: "toast", toast: "actionfail" } }], "ac-toast-key": ["Its key is no longer ours", { view: "home", f: { acn: "toast", toast: "actionkey" } }] }
  };
  const inOne = () => !["empty", "list", "typeask", "typewait", "typeno", "typemouse", "typemac", "typeos", "os", "install", "failed", "exported", "notexported", "imported"].includes(at());
  return {
    on: () => !!at(), open: () => S.view === "actions", page, button,
    bar: () => `<button class="back" data-go="home">${I.back}Home</button>${inOne() ? `<button class="back in-up" data-fx="acn::list:">${I.back}<span>Actions</span></button>` : `<button class="back in-up" data-go="settings">${I.back}<span>Settings</span></button>`}`,
    settings: () => at() ? grp("Actions", [`<div class="row noicon link" role="button" tabindex="0" data-go="actions"><span class="row-main"><span class="row-title">Actions</span><span class="row-sub">What a mouse button or a key can do: open something, type a text, press keys, put a scene on, use the mouse</span></span>${I.chev}</div>`]) : "",
    menu: () => at() === "tray" ? `<hr><div class="h" role="menuitem">Stop Sign-off</div>` : "",
    toasts: () => ({ actionfail: [I.warn, "var(--orange)", "Sign-off: nothing was typed", "The keyboard layout in use does not have every letter of this text."], actionkey: [I.warn, "var(--orange)", "Open Files has no key any more", "Your desktop took it back, so its button does nothing now. You can ask for it again on the page of the action."] }),
    scenes: Object.fromEntries(Object.entries(states).map(([g, s]) => [`Actions: ${g[0].toLowerCase()}${g.slice(1)}`, s]))
  };
})();
