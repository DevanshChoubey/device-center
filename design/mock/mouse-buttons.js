/* Mouse buttons: what a button of a Logitech mouse does while Device Center runs (feature 1B04). A row "Buttons" on the
   mouse's own page, then the mouse with its buttons and its programs, then one button. There is no Settings row and no list of mice. Loaded before the main script of index.html, which calls it
   only while a state of this file is open, so every approved state is as before. Notes: NOTES.md, "Mouse buttons".
   The words are those of crates/dc-app/src/screens/mouse_buttons.rs. Names and values are made up. */
const MBT = (() => {
  const at = () => FX() && S.f && S.f.mbt;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="mbt::${o.to}:"` : ""}><span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub ${o.err ? "scn-err" : ""}">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const lead = t => `<p class="chk-lead">${t}</p>`;
  const banner = (cls, bold, rest) => `<div class="banner ${cls}" role="status">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest || ""}</span></div>`;
  const chips = (all, on, name) => `<div class="f-pick" style="padding-top:14px"><span class="chips" role="group" aria-label="${name}">${all.map((t, i) => `<button class="chip" aria-pressed="${i === on}" data-fx="mbt::button:">${t}</button>`).join("")}</span></div>`;
  const LEAD = "A button of a Logitech mouse can do an action: open something, type a text, press keys, put a scene on or use the mouse. It works only while Device Center is running. Closed, or when the mouse is switched off and on, the button does what it always does.";
  const FOOT = "The left and right button are never given to an action, and keyboards are never touched. Nothing is kept in the mouse. Where two people are logged in at once, each one's Device Center can take the same mouse; on Linux only the one in front does, where the system says which that is. Nobody is known to have tried this on your model.";
  const MOVES = "While you hold a button that has a movement, Device Center is told how far the mouse moved. It reads nothing else of what you do with the mouse. Pressing it without moving does only what is chosen for Press.";
  /* Ready choices, as this system can do them (Windows and macOS also have all windows and the desktops beside), then the
     person's own actions. Media and volume keys cannot be pressed yet. */
  const CHOICES = ["Back", "Forward", "Middle click", "Copy", "Paste", "Undo", "Show all windows", "Previous desktop", "Next desktop", "Open Files", "Office", "New action…"];
  const ALONE = "While holding and moving has a job, a press of this button does nothing unless you choose something here.";
  const way = (t, on) => `<div class="group-title">${t}</div><div class="group">${chips([t === "Press" ? "As always" : "No action", ...CHOICES], on, t)}</div>`;
  const asleep = () => `${head("Logitech MX Master 3S")}${banner("warn", "The mouse is asleep or switched off.", "Its buttons are not active until it is on again.")}<p class="footnote">${FOOT}</p>`;
  const warn = () => at() === "inactive" ? banner("warn", "These buttons are not active right now.", "Device Center does not hear them yet.") : at() === "noperm" ? banner("warn", "Your desktop has not allowed Device Center to type.", "Choices that press keys do nothing. Allow it under Settings, Actions.") : "";
  const row = () => `${head("Logitech MX Master 3S")}${grp("Buttons", [line("Buttons", "What a button does while Device Center runs", "", { to: "mouse" })])}`;
  const buttonRows = [["Middle button", "Does what it always does"], ["Back", "Press: Copy and paste"], ["Forward", "Does what it always does"],
    ["Thumb button", "Press: Open Files, then Office · Hold and move left: Office"], ["Button behind the wheel", "Does what it always does"]];
  const programs = () => at() === "adding" ? `<div class="status-line" role="status"><span class="spin-s"></span><span class="acn-grow">Switch to the program now. Device Center takes the next one that comes to the front.</span><button class="btn small" data-fx="mbt::mouse:">Cancel</button></div>` : `<div class="f-pick"><span class="chips" role="group" aria-label="Program">${["Always", "firefox", "code"].map((p, i) => `<button class="chip" aria-pressed="${i === (at() === "program" ? 1 : 0)}" data-fx="mbt::${i === 1 ? "program" : "mouse"}:">${p}</button>`).join("")}<button class="chip" aria-pressed="false" data-fx="mbt::adding:">Add a program…</button></span></div>`;
  const mouse = () => `${head("Logitech MX Master 3S")}${at() === "notconfirmed" ? banner("warn", "The mouse did not confirm every button.", "The others work. Device Center tries again.") : ""}${warn()}${at() === "gnome" ? banner("info", "This desktop does not say which program is in front.", "Buttons do the same in every program.") : ""}
    ${at() === "reading" ? `<div class="group"><div class="status-line" role="status"><span class="spin-s"></span><span>Asking the mouse which buttons it has…</span></div></div>` : `
    ${at() === "gnome" ? "" : grp("For", [programs()], at() === "program" ? "For firefox, a button without an action of its own does what it does always. <button class='btn small' data-fx='mbt::mouse:'>Remove firefox</button>" : "")}
    ${grp("Buttons", buttonRows.map(([n, s]) => line(n, at() === "program" && n === "Back" ? "Press: New tab" : s, "", { to: "button" })))}
    <p class="footnote">${FOOT}</p>`}`;
  const button = () => `${head("Thumb button")}${lead("Choose what Thumb button of Logitech MX Master 3S does.")}
    ${way("Press", at() === "press-alone" ? 0 : 4)}${at() === "press-alone" ? `<p class="footnote">${ALONE}</p>` : ""}
    ${at() === "simple" ? "" : ["Hold and move up", "Hold and move down", "Hold and move left", "Hold and move right"].map((t, i) => way(t, i === 2 ? 11 : 0)).join("")}
    <p class="footnote">Choose several and they are done one after the other, in the order you choose them. If one fails, the rest is not done. ${at() === "simple" ? "This button cannot be held and moved. " : MOVES + " "}${FOOT}</p>`;
  const page = () => ({ row, mouse, program: mouse, adding: mouse, notconfirmed: mouse, gnome: mouse, reading: mouse, inactive: mouse, noperm: mouse, asleep, button, "press-alone": button, simple: button })[at()]();
  const V = k => ({ view: "mousebuttons", f: { mbt: k } });
  const states = {
    "The row": { "mb-row": ["On the page of a Logitech mouse", V("row")] },
    "One mouse": { "mb-mouse": ["Its buttons", V("mouse")], "mb-program": ["For one program", V("program")], "mb-adding": ["Adding a program", V("adding")], "mb-reading": ["Asking the mouse", V("reading")], "mb-not-confirmed": ["A button was not confirmed", V("notconfirmed")], "mb-gnome": ["No program in front (GNOME on Wayland)", V("gnome")], "mb-inactive": ["The buttons are not active", V("inactive")], "mb-no-permission": ["Not allowed to type", V("noperm")], "mb-asleep": ["The mouse is asleep", V("asleep")] },
    "One button": { "mb-button": ["A button that can be held and moved", V("button")], "mb-press-alone": ["Only a movement has a job", V("press-alone")], "mb-button-simple": ["A button that only presses", V("simple")] }
  };
  const deeper = () => ["button", "simple", "press-alone"].includes(at());
  return {
    on: () => !!at(), open: () => S.view === "mousebuttons" && !!at(), page,
    bar: () => `<button class="back" data-go="home">${I.back}Home</button>${at() === "row" ? "" : `<button class="back in-up" data-fx="mbt::${deeper() ? "mouse" : "row"}:">${I.back}<span>Logitech MX Master 3S</span></button>`}`,
    scenes: Object.fromEntries(Object.entries(states).map(([g, s]) => [`Mouse buttons: ${g[0].toLowerCase()}${g.slice(1)}`, s]))
  };
})();
