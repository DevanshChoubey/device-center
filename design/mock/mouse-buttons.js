/* Mouse buttons: what a button of a Logitech mouse does while Device Center runs (feature 1B04). Settings, "Mouse buttons":
   the mice, one mouse with its buttons and its programs, one button. Loaded before the main script of index.html, which calls it
   only while a state of this file is open, so every approved state is as before. Notes: NOTES.md, "Mouse buttons".
   The words are those of crates/dc-app/src/screens/mouse_buttons.rs. Names and values are made up. */
const MBT = (() => {
  const at = () => FX() && S.f && S.f.mbt;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="mbt::${o.to}:"` : ""}><span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub ${o.err ? "scn-err" : ""}">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const lead = t => `<p class="chk-lead">${t}</p>`;
  const banner = (cls, bold, rest) => `<div class="banner ${cls}" role="status">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest || ""}</span></div>`;
  const chips = (all, on, name) => `<div class="f-pick"><span class="chips" role="group" aria-label="${name}">${all.map((t, i) => `<button class="chip" aria-pressed="${i === on}" data-fx="mbt::button:">${t}</button>`).join("")}</span></div>`;
  const LEAD = "A button of a Logitech mouse can do an action: open something, type a text, press keys, put a scene on or use the mouse. It works only while Device Center is running. Closed, or when the mouse is switched off and on, the button does what it always does.";
  const FOOT = "The left and right button are never given to an action, and keyboards are never touched. Nothing is kept in the mouse. Nobody is known to have tried this on your model.";
  const MOVES = "While you hold a button that has a movement, Device Center is told how far the mouse moved. It reads nothing else of what you do with the mouse. Pressing it without moving does only what is chosen for Press.";
  const ACTIONS = ["Nothing", "Open Files", "Copy and paste", "Office", "New action…"];
  const row = (t, on) => `<div class="group-title">${t}</div><div class="group">${chips(ACTIONS, on, t)}</div>`;
  const mice = () => `${head("Mouse buttons")}${lead(LEAD)}
    ${at() === "none" ? `<div class="group">${line("No Logitech mouse whose buttons can be told apart is on", "Switch it on, or connect its receiver.")}</div>` : `<div class="group">${line("Logitech MX Master 3S", "2 buttons have an action", "", { to: "mouse" })}${line("Logitech MX Ergo", "No button has an action", "", { to: "mouse" })}</div>`}
    <p class="footnote">${FOOT}</p>`;
  const buttonRows = [["Middle button", "Does what it always does"], ["Back", "Press: Copy and paste"], ["Forward", "Does what it always does"],
    ["Thumb button", "Press: Open Files · Hold and move left: Office"], ["Button behind the wheel", "Does what it always does"]];
  const programs = () => at() === "adding" ? `<div class="status-line" role="status"><span class="spin-s"></span><span class="acn-grow">Switch to the program now. Device Center takes the next one that comes to the front.</span><button class="btn small" data-fx="mbt::mouse:">Cancel</button></div>` : `<div class="f-pick"><span class="chips" role="group" aria-label="Program">${["Always", "firefox", "code"].map((p, i) => `<button class="chip" aria-pressed="${i === (at() === "program" ? 1 : 0)}" data-fx="mbt::${i === 1 ? "program" : "mouse"}:">${p}</button>`).join("")}<button class="chip" aria-pressed="false" data-fx="mbt::adding:">Add a program…</button></span></div>`;
  const mouse = () => `${head("Logitech MX Master 3S")}${at() === "notconfirmed" ? banner("warn", "The mouse did not confirm every button.", "The others work. Device Center tries again.") : ""}${at() === "gnome" ? banner("info", "This desktop does not say which program is in front.", "Buttons do the same in every program.") : ""}
    ${at() === "reading" ? `<div class="group"><div class="status-line" role="status"><span class="spin-s"></span><span>Asking the mouse which buttons it has…</span></div></div>` : `
    ${at() === "gnome" ? "" : grp("For", [programs()], at() === "program" ? "For firefox, a button without an action of its own does what it does always. <button class='btn small' data-fx='mbt::mouse:'>Remove firefox</button>" : "")}
    ${grp("Buttons", buttonRows.map(([n, s]) => line(n, at() === "program" && n === "Back" ? "Press: New tab" : s, "", { to: "button" })))}
    <p class="footnote">${FOOT}</p>`}`;
  const button = () => `${head("Thumb button")}${lead("Choose what Thumb button of Logitech MX Master 3S does.")}
    ${row("Press", 1)}
    ${at() === "simple" ? "" : ["Hold and move up", "Hold and move down", "Hold and move left", "Hold and move right"].map((t, i) => row(t, i === 2 ? 3 : 0)).join("")}
    <p class="footnote">${at() === "simple" ? "This button cannot be held and moved. " : MOVES + " "}${FOOT}</p>`;
  const page = () => ({ mice, none: mice, mouse, program: mouse, adding: mouse, notconfirmed: mouse, gnome: mouse, reading: mouse, button, simple: button })[at()]();
  const V = k => ({ view: "mousebuttons", f: { mbt: k } });
  const states = {
    "The pages": { "mb-settings": ["The row in Settings", { view: "settings", f: { mbt: "row" } }], "mb-mice": ["The mice", V("mice")], "mb-none": ["No mouse", V("none")] },
    "One mouse": { "mb-mouse": ["Its buttons", V("mouse")], "mb-program": ["For one program", V("program")], "mb-adding": ["Adding a program", V("adding")], "mb-reading": ["Asking the mouse", V("reading")], "mb-not-confirmed": ["A button was not confirmed", V("notconfirmed")], "mb-gnome": ["No program in front (GNOME on Wayland)", V("gnome")] },
    "One button": { "mb-button": ["A button that can be held and moved", V("button")], "mb-button-simple": ["A button that only presses", V("simple")] }
  };
  const inOne = () => !["row", "mice", "none"].includes(at());
  return {
    on: () => !!at(), open: () => S.view === "mousebuttons" && !!at(), page,
    bar: () => `<button class="back" data-go="home">${I.back}Home</button>${inOne() ? `<button class="back in-up" data-fx="mbt::${["button", "simple"].includes(at()) ? "mouse" : "mice"}:">${I.back}<span>${["button", "simple"].includes(at()) ? "Logitech MX Master 3S" : "Mouse buttons"}</span></button>` : `<button class="back in-up" data-go="settings">${I.back}<span>Settings</span></button>`}`,
    settings: () => at() ? grp("Mouse buttons", [`<div class="row noicon link" role="button" tabindex="0" data-fx="mbt::mice:"><span class="row-main"><span class="row-title">Mouse buttons</span><span class="row-sub">What a button of a Logitech mouse does while Device Center runs</span></span>${I.chev}</div>`]) : "",
    scenes: Object.fromEntries(Object.entries(states).map(([g, s]) => [`Mouse buttons: ${g[0].toLowerCase()}${g.slice(1)}`, s]))
  };
})();
