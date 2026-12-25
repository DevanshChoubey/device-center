/* Macros stored in the mouse (Logitech and Razer): the row on the page of a mouse, the page of its macros, making one, and the kind "Macros" on
   the page of what each button does. Loaded after inputs.js, whose hooks it wraps: it draws only while a scene of this file is open (S.f.mac), so
   every approved scene is as before. The recorder, its rows and its words are those of "Actions" (feat/actions, actions.js), which are played by the
   app while it runs; these are played by the mouse itself. Notes: NOTES.md, "Macros stored in the mouse". Names and values are made up. */
const MAC = (() => {
  const at = () => FX() && S.f && S.f.mac;
  const RZ = "inmouse", LG = "inlogi";
  const esc = t => t.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/"/g, "&quot;");
  const go = (k, label, cls = "small", off, aria) => `<button class="btn ${cls}" data-fx="mac::${k}:" ${aria ? `aria-label="${aria}"` : ""} ${off ? "disabled" : ""}>${label}</button>`;
  const line = (title, sub, right, o = {}) => `<div class="row noicon ${o.to ? "link" : ""}" ${o.to ? `role="button" tabindex="0" data-fx="mac::${o.to}:"` : ""}><span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub ${o.err ? "scn-err" : ""}">${sub}</span>` : ""}</span>${right || ""}${o.to ? I.chev : ""}</div>`;
  const val = t => `<span class="row-value">${t}</span>`;
  const grp = (title, rows, note) => `<div class="group-title">${title}</div><div class="group">${rows.filter(Boolean).join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}`;
  const head = t => `<div class="home-head chk-head"><h1>${t}</h1></div>`;
  const lead = t => `<p class="chk-lead">${t}</p>`;
  const acts = (...b) => `<div class="chk-actions">${b.join("")}</div>`;
  const banner = (cls, bold, rest, right) => `<div class="banner ${cls}" role="status">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest || ""}</span>${right || ""}</div>`;
  const spin = t => `<div class="status-line" role="status"><span class="spin-s"></span><span>${t}</span></div>`;
  const keys = t => `<span class="f-keys">${t.split(" ").map(c => `<kbd>${c}</kbd>`).join("")}</span>`;
  const step = (value, name) => `<span class="mac-step"><button class="btn small" aria-label="${name}: less">−</button><span class="row-value">${value}</span><button class="btn small" aria-label="${name}: more">+</button></span>`;
  const seg = (all, on, name, to) => `<span class="seg wrap" role="group" aria-label="${name}">${all.map((t, i) => `<button class="${i === on ? "on" : ""}" aria-pressed="${i === on}" ${i === on ? "" : `data-fx="mac::${to[i]}:"`}>${t}</button>`).join("")}</span>`;
  const logi = d => d.id === LG;

  /* ---- Words ---- */
  const WORKS = "A macro is stored in the mouse. It works without Device Center, also on another computer.";
  const NOTES = "Some games forbid macros and can ban you for them. The maker's program may write over a macro. Anyone who has the mouse can play it, so do not put a password in it.";
  const TRIED = `As far as we know, nobody has tried to store a macro on this model yet. It counts only when the mouse gives the macro back unchanged.`;
  const last = () => `${WORKS} ${NOTES}${S.f["mac.seen"] ? "" : " " + TRIED}`;

  const choose = () => `<div class="group">${row({ title: "What each button does", sub: "To store a macro, choose its button there, then Macros", link: true, go: "sub:in-map" })}</div>`;

  /* ---- The page of its macros ---- */
  const LIST = [["Copy and paste", "Presses 3 keys, 2 times", "Thumb button", "one"], ["Push to talk", "Presses 1 key, again while the button is held", "No button has it", "held"]];
  const HALF = ["Sign-off", "Only a part of it is in the mouse. No button has it.", "half"];
  const room = d => logi(d) ? line("Room", "Each macro takes one free place, also after its button does something else again. Device Center does not empty a place.", val("7 of 10 places free")) : line("Room", "", val("97 of 100 macros free"));
  const list = (d, said, o = {}) => `${head("Macros")}${said || ""}${lead(WORKS)}
    ${choose()}
    ${grp("Stored by Device Center", [...(o.all || LIST).map(([n, what, where, to]) => line(n, `${what} · ${where}`, "", { to })), o.half ? line(HALF[0], HALF[1], "", { to: HALF[2], err: true }) : ""])}
    ${grp("In this mouse", [line("Macros from other programs", "Device Center does not show, change or delete them.", val(o.others || "1")), o.full ? line("Room", logi(d) ? "Every place is used, or could not be read. A place that can't be read counts as used." : "The mouse takes no more macros. Delete one that no button needs.", val("None free"), { err: true }) : room(d)])}<p class="footnote">${last()}</p>`;

  /* ---- One macro ---- */
  const STEPS = [["Ctrl C", "0.05 s"], ["Alt Tab", "0.2 s"], ["Ctrl V", "0.05 s"]];
  const does = held => grp("What it does", held ? [line("1", "Then waits 0.05 s", keys("V")), line("Plays", "", val("Again while the button is held"))] : [...STEPS.map(([k, w], i) => line(String(i + 1), `Then waits ${w}`, keys(k))), line("Plays", "", val("2 times"))], "Keys are the places on a US keyboard. What is in the mouse can't be changed. To change it, store a new one.");
  const del = d => logi(d) ? "" : go("del", "Delete…", "");
  const one = (d, name, where, held, said) => `${head(name)}${said || ""}
    ${where ? acts(go("again", "Make a new one from it", "primary")) : del(d) && acts(del(d))}
    ${does(held)}${grp("Where it is", [where ? line(where, "In the profile in use", "", { to: "b-has" }) : line("No button has it", "Choose a button on the page of the buttons, then Macros.", "")], where ? (logi(d) ? "Put the original of the button back there. The macro then stays in the mouse." : "Put the original of the button back there. Then the macro can be deleted.") : "")}<p class="footnote">${last()}</p>`;
  const half = d => `${head("Sign-off")}${banner("warn", "Only a part of it is in the mouse.", "The mouse was unplugged while the macro was stored. No button has it, and every button does what it did before.")}
    ${grp("What to do", [line("Store it again", "It gets a new place in the mouse.", go("again", "Store again…")), line("The part in the mouse", logi(d) ? "It takes one place, and Device Center does not empty places." : "It takes one of 100 macros. Device Center deletes only what is byte for byte what it stored, so this part stays.", "")])}<p class="footnote">${last()}</p>`;

  /* ---- Making one ---- */
  const make = (d, o = {}) => { const held = o.held, rec = o.rec, none = o.none;
    return `${head("New macro")}
    <div class="group"><div class="row noicon"><span class="row-main"><span class="row-title">Name</span><span class="row-sub">Only here. The mouse does not store it.</span></span><input class="scn-name" value="${esc(held ? "Push to talk" : "Copy and paste")}" aria-label="Name"></div>
      <div class="row noicon"><span class="row-main"><span class="row-title">Button</span><span class="row-sub">Now: changes the DPI. You can put that back at any time.</span></span>${val(logi(d) ? "DPI shift button" : "Thumb button")}</div>
      <div class="row noicon"><span class="row-main"><span class="row-title">Plays</span></span>${seg(["So many times", "While the button is held"], held ? 1 : 0, "Plays", ["new", "newheld"])}</div></div>
    ${grp("Keys", [
      rec ? `<div class="status-line mac-rec" role="status"><i></i><span class="mac-grow"><b>Recording.</b> Press the keys now. Only this window hears them.</span>${go("new", "Stop recording")}</div>` : line(none ? "Record the keys" : "Record them again", "You press them in this window. Nothing is heard outside it, and nothing before you click.", go("record", "Record")),
      ...(none ? [] : (held ? [["V", "0.05 s"]] : STEPS.slice(0, rec ? 2 : 3)).map(([k, w]) => `<div class="row noicon"><span class="row-main">${keys(k)}</span><span class="row-value scn-dim">then wait</span>${rec ? val(w) : step(w, `Wait after ${k}`) + `<button class="btn small" aria-label="Remove: ${k}">Remove</button>`}</div>`)),
      none || rec || held ? "" : `<div class="row noicon"><span class="row-main"><span class="row-title">How many times</span></span>${step("2", "How many times")}</div>`,
      o.long ? line("Too long for this mouse", logi(d) ? "One macro has room for about 20 keys here. Remove some, or play it fewer times." : "Remove some keys.", "", { err: true }) : "", o.mods ? line("This mouse can't take it", "How Ctrl, Shift, Alt and Win are stored in a macro of this mouse is not known for certain. Use keys without them.", "", { err: true }) : ""],
      rec ? "Escape, Tab and Enter are recorded too. To end, click Stop recording or go to another window." : "Each key is pressed and let go, so none can stay down. They are the places on a US keyboard.")}
    ${o.state || acts(go("storing", "Store in the mouse", "primary", none || rec || o.long || o.mods), go("list", "Cancel", ""))}<p class="footnote">${last()}</p>`; };
  const doing = (n, t) => `<div class="group" style="margin-top:14px">${spin(`<b>Step ${n} of 3.</b> ${t} Leave the mouse plugged in.`)}</div>`;
  const BTN = d => logi(d) ? "DPI shift button" : "Thumb button";

  const pages = {
    list: d => list(d), empty: d => `${head("Macros")}${lead(WORKS)}${choose()}${grp("In this mouse", [line("Macros from other programs", "", val("None")), logi(d) ? line("Room", "Each macro takes one free place.", val("10 places free")) : line("Room", "", val("100 macros free"))])}<p class="footnote">${last()}</p>`,
    full: d => list(d, "", { full: true, others: logi(d) ? "8" : "98" }), listhalf: d => list(d, "", { half: true }),
    reading: () => `${head("Macros")}<div class="group" aria-busy="true">${spin("Asking the mouse for its macros…")}</div>`,
    none: () => `${head("Macros")}${banner("info", "This mouse has no memory for macros.", "It said so itself. An action of Device Center can press keys for you, but only while Device Center is running.")}`,
    unread: () => `${head("Macros")}${banner("warn", "The macros of this mouse could not be read.", "What was read agrees with itself only in part, so nothing is stored. Nothing was changed.", go("reading", "Try again"))}`,
    one: d => one(d, "Copy and paste", BTN(d)), held: d => one(d, "Push to talk", "", true), half,
    changed: d => one(d, "Copy and paste", "", false, banner("warn", "Something else is in its place now.", "Another program wrote there. Device Center leaves it alone and does not delete it.")).replace(go("del", "Delete…", ""), "").replace("Choose a button on the page of the buttons, then Macros.", "No button can get it any more."),
    delwait: d => one(d, "Push to talk", "", true, "").replace(/<div class="chk-actions">.*?<\/div>/s, `<div class="group" style="margin-top:14px">${spin("Reading every button and the macro once more, then deleting it…")}</div>`),
    deleted: d => list(d, banner("info", "Deleted.", "Push to talk is not in the mouse any more."), { all: LIST.slice(0, 1) }),
    delrefused: d => one(d, "Push to talk", "", true, banner("warn", "Not deleted.", "The Back button has it in profile 3. Put the original back there first.")),
    new: d => make(d), newnone: d => make(d, { none: true }), newheld: d => make(d, { held: true }), record: d => make(d, { rec: true }), again: d => make(d), newlong: d => make(d, { long: true }), newmods: d => make(d, { mods: true }),
    storing: d => make(d, { state: doing(1, "Storing the macro…") }), checking: d => make(d, { state: doing(2, "Reading it back…") }), binding: d => make(d, { state: doing(3, `Waiting for the mouse to confirm the ${BTN(d).toLowerCase()}…`) }),
    kept: d => make(d, { state: `${banner("warn", "The mouse did not keep the macro.", `It said yes, but gave something else back. The ${BTN(d).toLowerCase()} is unchanged.`)}${acts(go("storing", "Try again", "primary"), go("listhalf", "Back to Macros", ""))}` }),
    pulled: d => make(d, { state: `${banner("warn", "The mouse was unplugged while the macro was stored.", `The ${BTN(d).toLowerCase()} is unchanged. A part of the macro may be in the mouse; plug it in again to see.`)}${acts(go("listhalf", "Back to Macros", "primary"))}` }),
    nobutton: d => make(d, { state: `${banner("warn", "The macro is stored, but the button did not take it.", `The mouse did not confirm the ${BTN(d).toLowerCase()}. Open the page of the buttons to see what it does now.`, go("b-pick", "Open…"))}${acts(go("list", "Back to Macros", ""))}` })
  };
  const LISTS = ["list", "empty", "full", "listhalf", "reading", "none", "unread", "deleted"];

  /* ---- The kind "Macros" on the page of what each button does ---- */
  const btn = () => { const k = at(); return k && k.startsWith("b-") ? k.slice(2) : ""; };
  const pick = d => { const k = btn(), wait = k === "wait";
    const chip = (n, has) => `<button class="chip ${wait && n === LIST[0][0] ? "pending" : ""}" aria-pressed="${!!has}" ${wait ? "disabled" : ""} data-fx="mac::b-wait:" aria-label="${BTN(d)}: the macro ${n}">${n}</button>`;
    return `<div class="f-pick"><span class="chips">${LIST.map(([n]) => chip(n, k === "has" && n === LIST[0][0])).join("")}<button class="chip" aria-pressed="false" ${wait ? "disabled" : ""} data-fx="mac::newnone:">New macro…</button></span></div>
      ${k === "has" ? line(LIST[0][0], LIST[0][1], go("one", "Open…")) : ""}`; };
  const wrap = (name, f) => { const was = INP[name]; INP[name] = d => at() ? f(d, was) : was(d); };
  const onButtons = (d, was) => {
    const k = btn(), html = was(d); if (!k) return html;
    const [top, rest] = html.split('<div class="in-cats">'); if (!rest) return html;
    const end = rest.indexOf('<div class="f-pick">'), after = rest.indexOf("</div>", end) + 6;
    const cats = rest.slice(0, end).replace(/class="on" aria-pressed="true"/, 'class="" aria-pressed="false"').replace("</button>", `</button><button class="on" aria-pressed="true">Macros</button>`);
    const told = { wait: spin(`Waiting for ${d.name} to confirm the macro ${LIST[0][0]} on the ${BTN(d).toLowerCase()}…`), failed: `<div class="status-line err" role="status">${d.name} did not confirm the macro ${LIST[0][0]} on the ${BTN(d).toLowerCase()}. Still changes the DPI.</div>` }[k] || "";
    const name = t => t.replaceAll("Plays a macro · changed", `${LIST[0][0]} · changed`).replaceAll("Does now: plays a macro", `Does now: the macro ${LIST[0][0]}`);
    return name(`${top}${told}<div class="in-cats">${cats}${pick(d)}${rest.slice(after)}`).replace(/<\/p>\s*$/, ` ${WORKS} ${NOTES}</p>`);
  };
  wrap("sub", (d, was) => S.sub === "in-macros" ? (pages[at()] || pages.list)(d) : onButtons(d, was));
  wrap("page", (d, was) => { const html = was(d), sub = { row: "2 stored by Device Center", rownone: "None stored here", rowno: "This mouse has no memory for them" }[at()] || "";
    return html.includes('data-go="sub:in-map"') ? `${html.replace('data-go="sub:in-map"', 'data-go="sub:in-map" data-mac="1"')}<template data-macrow>${row({ icon: I.hand, color: d.tone, title: "Macros", sub: `Keys that the mouse presses by itself, without Device Center · ${sub}`, link: true, go: "sub:in-macros" })}</template>` : html; });
  wrap("bar", (d, was) => S.sub === "in-macros" ? `<button class="back" data-go="home">${I.back}Home</button>${LISTS.includes(at()) ? `<button class="back in-up" data-go="dev:${d.id}" title="${d.name}">${I.back}<span>${d.name}</span></button><span class="main-title">Macros</span>` : `<button class="back in-up" data-fx="mac::list:">${I.back}<span>Macros</span></button>`}` : was(d));
  wrap("dialog", (d, was) => S.dialog.kind !== "in-macro-del" ? was(d) : `<div class="scrim"><div class="dialog" role="dialog" aria-label="Delete Push to talk?"><div class="dialog-icon">${I.warn}</div><h2>Delete Push to talk?</h2><p>The macro is deleted from the mouse. Before that, Device Center reads it and every button once more, and stops if anything is not as it was stored.</p>
      <div class="facts"><div><span>Device</span><b>${d.name}</b></div><div><span>Part</span><b>The macro Push to talk</b></div><div><span>Effect</span><b>It is gone from the mouse</b></div><div><span>Stays as it is</span><b>Every button, the other macros, profiles, settings</b></div></div>
      <div class="dialog-actions"><button class="btn" data-close="1">Cancel</button><button class="btn red" data-close="1" data-fx="mac::delwait:">Delete</button></div></div></div>`);
  /* The row goes under "What each button does", in the same group. */
  const place = () => { const t = document.querySelector("template[data-macrow]"), after = document.querySelector("[data-mac]"); if (t && after) after.after(t.content.cloneNode(true)), t.remove(); };
  new MutationObserver(place).observe(document.documentElement, { childList: true, subtree: true });

  const V = (dev, f, o = {}) => ({ view: "device", dev, sub: "in-macros", ...o, f: { bat: "bat-inputs", "in.dev": dev, ...(dev === LG ? {} : { "mac.seen": o.seen || "" }), mac: f } });
  const P = (dev, f) => ({ view: "device", dev, f: { bat: "bat-inputs", "in.dev": dev, mac: f } });
  const B = (dev, f) => { const key = dev === LG ? "shift" : "thumb", has = f === "has"; return { view: "device", dev, sub: "in-map", f: { bat: "bat-inputs", "in.dev": dev, "in.key": key, [`${dev}.map`]: has ? `${key}=Plays a macro` : "-", mac: "b-" + f } }; };
  Object.assign(INP.scenes, {
    "Macros in the mouse: the pages": { "mc-row": ["The row on the page of the mouse", P(RZ, "row")], "mc-row-no": ["A mouse without a memory for them", P(RZ, "rowno")], "mc-list": ["Razer: its macros", V(RZ, "list")], "mc-list-seen": ["A model somebody stored macros on", V(RZ, "list", { seen: "1" })], "mc-list-logi": ["Logitech: its macros", V(LG, "list")], "mc-empty": ["None yet", V(RZ, "empty")],
      "mc-reading": ["Not read yet", V(RZ, "reading")], "mc-none": ["The mouse has no memory for them", V(RZ, "none")], "mc-unread": ["Could not be read", V(RZ, "unread")], "mc-full": ["No room left (Razer)", V(RZ, "full")], "mc-full-logi": ["No room left (Logitech)", V(LG, "full")], "mc-list-half": ["One is only half there", V(RZ, "listhalf")] },
    "Macros in the mouse: one macro": { "mc-one": ["A button has it", V(RZ, "one")], "mc-one-logi": ["Logitech: it stays in the mouse", V(LG, "one")], "mc-one-held": ["No button has it", V(RZ, "held")], "mc-half": ["Only half there", V(RZ, "half")], "mc-changed": ["Another program wrote there", V(RZ, "changed")],
      "mc-delete": ["Delete?", V(RZ, "held", { dialog: "in-macro-del" })], "mc-delete-wait": ["Deleting", V(RZ, "delwait")], "mc-deleted": ["Deleted", V(RZ, "deleted")], "mc-delete-no": ["A button in another profile has it", V(RZ, "delrefused")] },
    "Macros in the mouse: making one": { "mc-new": ["Keys, so many times", V(RZ, "new")], "mc-new-none": ["No keys yet", V(RZ, "newnone")], "mc-record": ["Recording", V(RZ, "record")], "mc-new-held": ["While the button is held", V(RZ, "newheld")], "mc-new-logi": ["Logitech", V(LG, "new")], "mc-new-long": ["Too long (Logitech)", V(LG, "newlong")], "mc-new-mods": ["Keys this mouse can't take", V(RZ, "newmods")],
      "mc-store": ["Storing", V(RZ, "storing")], "mc-store-check": ["Reading it back", V(RZ, "checking")], "mc-store-button": ["The button", V(RZ, "binding")], "mc-store-kept": ["The mouse did not keep it", V(RZ, "kept")], "mc-store-pulled": ["Unplugged meanwhile", V(RZ, "pulled")], "mc-store-button-failed": ["The button did not take it", V(RZ, "nobutton")] },
    "Macros in the mouse: on a button": { "mc-button": ["Choose a macro", B(RZ, "pick")], "mc-button-has": ["It has one", B(RZ, "has")], "mc-button-wait": ["Waiting for the mouse", B(RZ, "wait")], "mc-button-failed": ["Not confirmed", B(RZ, "failed")], "mc-button-logi": ["Logitech", B(LG, "has")] }
  });
  /* "Delete…" opens the dialog. */
  document.addEventListener("click", e => { const t = e.target.closest && e.target.closest('[data-fx="mac::del:"]'); if (!t) return; e.stopImmediatePropagation(); S.dialog = { kind: "in-macro-del", dev: S.dev }; render(); }, true);
  return { on: () => !!at() };
})();
