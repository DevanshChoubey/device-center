/* Macros stored in the mouse (Logitech and Razer): the row on the page of a mouse, the page of its macros, making one, and the kind "Macros" on
   the page of what each button does. Loaded after inputs.js, whose hooks it wraps: it draws only while a scene of this file is open (S.f.mac), so
   every approved scene is as before. The recorder, its rows and its words are those of "Actions" (actions.js), which are played by the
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
  const SHORT = "Stored in the mouse. Some games forbid macros.";
  const last = () => `${WORKS} ${NOTES}${S.f["mac.seen"] ? "" : " " + TRIED}`;

  const choose = () => `<div class="group">${row({ title: "What each button does", sub: "To store a macro, choose its button there, then Macros", link: true, go: "sub:in-map" })}</div>`;

  /* ---- The page of its macros ---- */
  const LIST = [["Copy and paste", "Presses 3 keys, 2 times", "Thumb button", "one"], ["Rapid fire V", "Presses 1 key, again while the button is held", "No button has it", "held"]];
  const HALF = ["Sign-off", "Only a part of it is in the mouse. No button has it.", "half"];
  const AGAIN = "A place is free again when no button uses its macro and you delete it.";
  const left = d => logi(d) ? "7 of 10 places free" : "97 of 100 places free";
  const room = d => line("Room", AGAIN, val(left(d)));
  const list = (d, said, o = {}) => `${head("Macros")}${said || ""}${lead(WORKS)}
    ${choose()}
    ${o.all && !o.all.length ? "" : grp("Stored by Device Center", [...(o.all || LIST).map(([n, what, where, to]) => line(n, `${what} · ${where}`, "", { to })), o.half ? line(HALF[0], HALF[1], "", { to: HALF[2], err: true }) : ""])}
    ${grp("In this mouse", [line("Macros from other programs", "Device Center does not show, change or delete them.", val(o.others || "1")), o.full ? line("Room", o.untold ? "This mouse does not tell which places are free, so nothing is stored." : logi(d) ? `Every place is used, or could not be read. ${AGAIN}` : `The mouse takes no more macros. ${AGAIN}`, val("None free"), { err: true }) : room(d)])}<p class="footnote">${SHORT}</p>`;

  /* ---- One macro ---- */
  const STEPS = [["Ctrl C", "0.05 s"], ["Alt Tab", "0.2 s"], ["Ctrl V", "0.05 s"]];
  const does = held => grp("What it does", held ? [line("1", "Then waits 0.05 s", keys("V")), line("Plays", "", val("Again while the button is held"))] : [...STEPS.map(([k, w], i) => line(String(i + 1), `Then waits ${w}`, keys(k))), line("Plays", "", val("2 times"))], "Keys are the places on a US keyboard. What is in the mouse can't be changed. To change it, store a new one.");
  const del = () => go("del", "Delete…", "");
  const one = (d, name, where, held, said) => `${head(name)}${said || ""}
    ${where ? acts(go("again", "Make a new one from it", "primary")) : del(d) && acts(del(d))}
    ${does(held)}${grp("Where it is", [where ? line(where, "In the profile in use", "", { to: "b-has" }) : line("No button has it", "Choose a button on the page of the buttons, then Macros.", "")], where ? "Put the original of the button back there. Then the macro can be deleted." : "")}<p class="footnote">${SHORT}</p>`;
  const half = (d, here) => `${head("Sign-off")}${banner("warn", "Only a part of it is in the mouse.", "Storing it was cut off. No button has it, and every button does what it did before.")}
    ${grp("What to do", [line("Store it again", "It gets a new place in the mouse.", go("again", "Store again…")), line("The part in the mouse", here ? "It takes one place. It can be deleted while the mouse stays plugged in." : logi(d) ? "It takes one place and stays there. Device Center empties a place only when it holds exactly the macro that was stored." : "It takes one place and stays there. The mouse was unplugged since, and Device Center can't tell it from another mouse of this model.", here ? go("del", "Delete…") : "")])}<p class="footnote">${SHORT}</p>`;

  /* One that is not in the mouse any more: only the entry here can go. */
  const away = (d, title, text) => one(d, "Rapid fire V", "", true, banner("warn", title, text)).replace(acts(del(d)), grp("What to do", [line("Store it again", "It gets a new place in the mouse.", go("again", "Store again…")), line("This entry", "It goes from this list. If the macro turns up in this mouse again, it is shown again.", go("hidden", "Hide this entry"))])).replace("Choose a button on the page of the buttons, then Macros.", "No button can get it any more.").replace(`<p class="footnote">${SHORT}</p>`, "");

  /* ---- Making one ---- */
  const make = (d, o = {}) => { const held = o.held, rec = o.rec, none = o.none;
    return `${head("New macro")}
    <div class="group"><div class="row noicon"><span class="row-main"><span class="row-title">Name</span><span class="row-sub">Only here. The mouse does not store it.</span></span><input class="scn-name" value="${esc(held ? "Rapid fire V" : "Copy and paste")}" aria-label="Name"></div>
      ${o.choose ? `<div class="row noicon"><span class="row-main"><span class="row-title">Button</span><span class="row-sub">Which one plays it</span></span></div><div class="f-pick"><span class="chips">${["Middle button", "Wheel left", "Wheel right", "DPI up", "DPI down", "Forward button", "Back button", "Thumb button"].map(b => `<button class="chip" aria-pressed="false">${b}</button>`).join("")}</span></div>` : `<div class="row noicon"><span class="row-main"><span class="row-title">Button</span><span class="row-sub">Does now: changes the DPI. You can put that back at any time.</span></span>${val(BTN(d))}</div>`}
      ${line("Room", "Each macro takes one place.", val(left(d)))}
      <div class="row noicon"><span class="row-main"><span class="row-title">Plays</span></span>${seg(["A number of times", "While the button is held"], held ? 1 : 0, "Plays", ["new", "newheld"])}</div>${held ? `<div class="f-text">Presses the keys again and again. It does not hold a key down.</div>` : ""}</div>
    ${grp("Keys", [
      rec ? `<div class="status-line mac-rec" role="status"><i></i><span class="mac-grow"><b>Recording.</b> Press the keys now. Only this window hears them.</span>${go("new", "Stop recording")}</div>` : line(none ? "Record the keys" : "Record them again", "You press them in this window. Nothing is heard outside it, and nothing before you click.", go("record", "Record")),
      ...(none ? [] : (held ? [["V", "0.05 s"]] : STEPS.slice(0, rec ? 2 : 3)).map(([k, w]) => `<div class="row noicon"><span class="row-main">${keys(k)}</span><span class="row-value scn-dim">then wait</span>${rec ? val(w) : step(w, `Wait after ${k}`) + `<button class="btn small" aria-label="Remove: ${k}">Remove</button>`}</div>`)),
      none || rec || held ? "" : `<div class="row noicon"><span class="row-main"><span class="row-title">How many times</span></span>${step("2", "How many times")}</div>`,
      o.long ? line("Too long for this mouse", logi(d) ? "One macro has room for about 20 keys here. Remove some, or play it fewer times." : "Remove some keys.", "", { err: true }) : "", none || held || logi(d) ? "" : line("Ctrl, Shift, Alt and Win are not tried", "Nobody is known to have tried them in a macro of such a mouse. It counts only when the mouse gives the macro back unchanged.")],
      rec ? "Escape, Tab and Enter are recorded too. To end, click Stop recording or go to another window." : "Each key is pressed and let go, so none can stay down. They are the places on a US keyboard.")}
    ${o.state || acts(go("storing", "Store in the mouse", "primary", none || rec || o.long || o.choose), go("b-pick", "Cancel", ""))}<p class="footnote">${last()}</p>`; };
  const doing = (n, t) => `<div class="group" style="margin-top:14px">${spin(`<b>Step ${n} of 3.</b> ${t} Leave the mouse plugged in.`)}</div>`;
  const BTN = d => logi(d) ? "DPI shift button" : "Thumb button";

  const pages = {
    list: d => list(d), empty: d => `${head("Macros")}${lead(WORKS)}${choose()}${grp("In this mouse", [line("Macros from other programs", "", val("None")), logi(d) ? line("Room", "Each macro takes one place.", val("10 places free")) : line("Room", "Each macro takes one place.", val("100 places free"))])}<p class="footnote">${SHORT}</p>`,
    full: d => list(d, "", { full: true, others: logi(d) ? "8" : "98" }), untold: d => list(d, "", { full: true, untold: true, all: [], others: "None" }), listhalf: d => list(d, "", { half: true }),
    reading: () => `${head("Macros")}<div class="group" aria-busy="true">${spin("Asking the mouse for its macros…")}</div>`,
    none: () => `${head("Macros")}${banner("info", "This mouse has no memory for macros.", "It said so itself. An action of Device Center can press keys for you, but only while Device Center is running.")}`,
    unread: () => `${head("Macros")}${banner("warn", "The macros of this mouse could not be read.", "What was read agrees with itself only in part, so nothing is stored. Nothing was changed.", go("reading", "Try again"))}`,
    one: d => one(d, "Copy and paste", BTN(d)), held: d => one(d, "Rapid fire V", "", true), half: d => half(d), halfhere: d => half(d, true),
    changed: d => away(d, "Something else is in its place now.", "Another program wrote there. Device Center leaves it alone and does not delete it."),
    gone: d => away(d, "It is not in this mouse any more.", "Another program deleted it, or this is another mouse of the same model."),
    damaged: d => away(d, "Its place in the mouse is damaged.", "The macro can't be read there, and that won't change by itself. You can store it again in a new place."),
    unsure: d => `${head("Rapid fire V")}${banner("warn", "It could not be read now.", "What is in its place is not known, so it is not given to a button and not deleted.")}
      ${grp("What to do", [line("Read the macros again", "It can be over in a moment.", go("reading", "Try again"))])}${does(true)}<p class="footnote">${SHORT}</p>`,
    roomunknown: d => list(d, banner("warn", "Nothing can be stored now.", "Which places of this mouse are free is not known.", go("reading", "Try again"))).replace(line("Room", AGAIN, val(left(d))), line("Room", "Not everything in the memory of the mouse could be read, so nobody can tell which places are free.", val("Not known now"))),
    hidden: d => list(d, banner("info", "Entry hidden.", "Rapid fire V is not in this list any more. If it turns up in this mouse again, it is shown again."), { all: LIST.slice(0, 1) }),
    uncertain: d => list(d, banner("warn", "The macros of this mouse could not be read.", "Not everything in the memory of the mouse could be read, so nobody can tell which places are free.", go("reading", "Try again"))).replace(lead(WORKS), `${lead(WORKS)}<p class="footnote mac-old" style="margin-bottom:12px">Values from 14:05.</p>`),
    delwait: d => one(d, "Rapid fire V", "", true, "").replace(/<div class="chk-actions">.*?<\/div>/s, `<div class="group" style="margin-top:14px">${spin("Reading every button and the macro once more, then deleting it…")}</div>`),
    deleted: d => list(d, banner("info", "Deleted.", "Rapid fire V is not in the mouse any more."), { all: LIST.slice(0, 1) }),
    delrefused: d => one(d, "Rapid fire V", "", true, banner("warn", "Not deleted.", "The Back button has it in profile 3. Put the original back there first.")),
    new: d => make(d), newnone: d => make(d, { none: true }), newheld: d => make(d, { held: true }), record: d => make(d, { rec: true }), again: d => make(d), newlong: d => make(d, { long: true }), newchoose: d => make(d, { choose: true }),
    storing: d => make(d, { state: doing(1, "Storing the macro…") }), checking: d => make(d, { state: doing(2, "Reading it back…") }), binding: d => make(d, { state: doing(3, `Waiting for the mouse to confirm the ${BTN(d).toLowerCase()}…`) }),
    kept: d => make(d, { state: `${banner("warn", "The mouse did not keep the macro.", `It stayed busy, or gave something else back. The ${BTN(d).toLowerCase()} is unchanged. The one that failed may still take a place, and each new try takes another.`)}${acts(go("storing", "Try again", "primary"), go("listhalf", "Go to Macros", ""))}` }),
    kept3: d => make(d, { state: `${banner("warn", "The mouse did not keep the macro three times in a row.", `It is not tried again. The ${BTN(d).toLowerCase()} is unchanged. Those that failed may still take a place; Macros shows them.`)}${acts(go("listhalf", "Go to Macros", "primary"))}` }),
    pulled: d => make(d, { state: `${banner("warn", "The mouse was unplugged while the macro was stored.", `The ${BTN(d).toLowerCase()} is unchanged. A part of the macro may be in the mouse; plug it in again to see.`)}${acts(go("listhalf", "Go to Macros", "primary"))}` }),
    nobutton: d => make(d, { state: `${banner("warn", "The macro is stored, but the button did not take it.", `The mouse did not confirm the ${BTN(d).toLowerCase()}. Open the page of the buttons to see what it does now.`, go("b-pick", "Open…"))}${acts(go("list", "Go to Macros", ""))}` })
  };
  const FROM_BUTTON = ["new", "newnone", "newheld", "record", "newlong", "storing", "checking", "binding", "kept", "kept3", "pulled", "nobutton"];
  const LISTS = ["untold", "list", "empty", "full", "listhalf", "reading", "none", "unread", "uncertain", "roomunknown", "deleted", "hidden"];

  /* ---- The kind "Macros" on the page of what each button does ---- */
  const btn = () => { const k = at(); return k && k.startsWith("b-") ? k.slice(2) : ""; };
  const pick = d => { const k = btn(), wait = k === "wait";
    const chip = (n, has) => `<button class="chip ${wait && n === LIST[0][0] ? "pending" : ""}" aria-pressed="${!!has}" ${wait ? "disabled" : ""} data-fx="mac::b-wait:" aria-label="${BTN(d)}: the macro ${n}">${n}</button>`;
    return `<div class="f-text">Stored in the mouse, works without Device Center</div>${k === "action" ? `<div class="f-text">It does the action Open Files now. A macro takes its place; the action stays in Device Center.</div>` : ""}<div class="f-pick"><span class="chips">${LIST.map(([n]) => chip(n, ["has", "both"].includes(k) && n === LIST[0][0])).join("")}<button class="chip" aria-pressed="false" ${wait ? "disabled" : ""} data-fx="mac::newnone:">New macro…</button></span></div>
      ${["has", "both"].includes(k) ? line(LIST[0][0], LIST[0][1], go("one", "Open…")) : ""}${k === "both" ? line("It also does the action Open Files", "It presses F16, the key of that action. While Device Center runs, both happen.", "") : ""}`; };
  const wrap = (name, f) => { const was = INP[name]; INP[name] = d => at() ? f(d, was) : was(d); };
  const onButtons = (d, was) => {
    const k = btn(), html = was(d); if (!k) return html;
    const [top, rest] = html.split('<div class="in-cats">'); if (!rest) return html;
    const end = rest.indexOf('<div class="f-pick">'), after = rest.indexOf("</div>", end) + 6;
    const cats = rest.slice(0, end).replace(/class="on" aria-pressed="true"/, 'class="" aria-pressed="false"').replace(/<button[^>]*>Media<\/button>/, m => `<button class="" aria-pressed="false">Actions</button><button class="on" aria-pressed="true">Macros</button>${m}`);
    const told = { wait: spin(`Waiting for ${d.name} to confirm the macro ${LIST[0][0]} on the ${BTN(d).toLowerCase()}…`), failed: `<div class="status-line err" role="status">${d.name} did not confirm the macro ${LIST[0][0]} on the ${BTN(d).toLowerCase()}. Still changes the DPI.</div>` }[k] || "";
    const name = t => t.replaceAll("Plays a macro · changed", `${LIST[0][0]} · changed`).replaceAll("Does now: plays a macro", `Does now: the macro ${LIST[0][0]}`).replaceAll("F16 · changed", "Open Files · changed").replaceAll("Does now: F16", "Does now: the action Open Files");
    return name(`${top}${told}<div class="in-cats">${cats}${pick(d)}${rest.slice(after)}`).replace(/<\/p>\s*$/, ` ${SHORT}</p>`);
  };
  wrap("sub", (d, was) => S.sub === "in-macros" ? (pages[at()] || pages.list)(d) : onButtons(d, was));
  wrap("page", (d, was) => { const html = was(d), sub = { row: "2 stored by Device Center", rownone: "None stored here", rowno: "This mouse has no memory for them" }[at()] || "";
    return html.includes('data-go="sub:in-map"') ? `${html.replace('data-go="sub:in-map"', 'data-go="sub:in-map" data-mac="1"')}<template data-macrow>${row({ icon: I.hand, color: d.tone, title: "Macros", sub: `Keys that the mouse presses by itself, without Device Center · ${sub}`, link: true, go: "sub:in-macros" })}</template>` : html; });
  wrap("bar", (d, was) => S.sub === "in-macros" ? `<button class="back" data-go="home">${I.back}Home</button>${LISTS.includes(at()) ? `<button class="back in-up" data-go="dev:${d.id}" title="${d.name}">${I.back}<span>${d.name}</span></button><span class="main-title">Macros</span>` : `<button class="back in-up" data-fx="mac::${FROM_BUTTON.includes(at()) ? "b-pick" : "list"}:">${I.back}<span>${FROM_BUTTON.includes(at()) ? "Buttons" : "Macros"}</span></button>`}` : was(d));
  wrap("dialog", (d, was) => S.dialog.kind !== "in-macro-del" ? was(d) : `<div class="scrim"><div class="dialog" role="dialog" aria-label="Delete Rapid fire V?"><div class="dialog-icon">${I.warn}</div><h2>Delete Rapid fire V?</h2><p>The macro is deleted from the mouse. Before that, Device Center reads it and every button once more, and stops if anything is not as it was stored.</p>
      <div class="facts"><div><span>Device</span><b>${d.name}</b></div><div><span>Model</span><b>Mouse · USB receiver</b></div><div><span>Part</span><b>The macro Rapid fire V</b></div><div><span>Effect</span><b>It is gone from the mouse</b></div><div><span>Stays as it is</span><b>Every button, the other macros, profiles, settings</b></div></div>
      <div class="dialog-actions"><button class="btn" data-close="1">Cancel</button><button class="btn red" data-close="1" data-fx="mac::delwait:">Delete</button></div></div></div>`);
  /* The row goes under "What each button does", in the same group. */
  const place = () => { const t = document.querySelector("template[data-macrow]"), after = document.querySelector("[data-mac]"); if (t && after) after.after(t.content.cloneNode(true)), t.remove(); };
  new MutationObserver(place).observe(document.documentElement, { childList: true, subtree: true });

  const V = (dev, f, o = {}) => ({ view: "device", dev, sub: "in-macros", ...o, f: { bat: "bat-inputs", "in.dev": dev, ...(dev === LG ? {} : { "mac.seen": o.seen || "" }), mac: f } });
  const P = (dev, f) => ({ view: "device", dev, f: { bat: "bat-inputs", "in.dev": dev, mac: f } });
  const B = (dev, f) => { const key = dev === LG ? "shift" : "thumb", has = ["has", "both"].includes(f), act = f === "action"; return { view: "device", dev, sub: "in-map", f: { bat: "bat-inputs", "in.dev": dev, "in.key": key, [`${dev}.map`]: has ? `${key}=Plays a macro` : act ? `${key}=F16` : "-", mac: "b-" + f } }; };
  Object.assign(INP.scenes, {
    "Macros in the mouse: the pages": { "mc-row": ["The row on the page of the mouse", P(RZ, "row")], "mc-row-no": ["A mouse without a memory for them", P(RZ, "rowno")], "mc-list": ["Razer: its macros", V(RZ, "list")], "mc-list-seen": ["A model somebody stored macros on", V(RZ, "list", { seen: "1" })], "mc-list-logi": ["Logitech: its macros", V(LG, "list")], "mc-empty": ["None yet", V(RZ, "empty")],
      "mc-reading": ["Not read yet", V(RZ, "reading")], "mc-none": ["The mouse has no memory for them", V(RZ, "none")], "mc-unread": ["Could not be read", V(RZ, "unread")], "mc-uncertain": ["Could not be read again", V(LG, "uncertain")], "mc-room-unknown": ["Which places are free is not known", V(LG, "roomunknown")], "mc-full": ["No room left (Razer)", V(RZ, "full")], "mc-full-logi": ["No room left (Logitech)", V(LG, "full")], "mc-untold": ["A mouse that does not tell its free places", V(LG, "untold")], "mc-list-half": ["One is only half there", V(RZ, "listhalf")] },
    "Macros in the mouse: one macro": { "mc-one": ["A button has it", V(RZ, "one")], "mc-one-logi": ["Logitech", V(LG, "one")], "mc-one-held": ["No button has it", V(RZ, "held")], "mc-half": ["Only half there, unplugged since", V(RZ, "half")], "mc-half-here": ["Only half there, still plugged in", V(RZ, "halfhere")], "mc-half-logi": ["Only half there (Logitech)", V(LG, "half")], "mc-changed": ["Another program wrote there", V(RZ, "changed")], "mc-gone": ["Not in this mouse any more", V(RZ, "gone")], "mc-hidden": ["Its entry was hidden", V(RZ, "hidden")], "mc-damaged": ["Its place is damaged (Logitech)", V(LG, "damaged")], "mc-unsure": ["Could not be read now", V(LG, "unsure")],
      "mc-delete": ["Delete?", V(RZ, "held", { dialog: "in-macro-del" })], "mc-delete-wait": ["Deleting", V(RZ, "delwait")], "mc-deleted": ["Deleted", V(RZ, "deleted")], "mc-delete-no": ["A button in another profile has it", V(RZ, "delrefused")] },
    "Macros in the mouse: making one": { "mc-new": ["Keys, a number of times", V(RZ, "new")], "mc-new-none": ["No keys yet", V(RZ, "newnone")], "mc-record": ["Recording", V(RZ, "record")], "mc-new-held": ["While the button is held", V(RZ, "newheld")], "mc-new-logi": ["Logitech", V(LG, "new")], "mc-new-long": ["Too long (Logitech)", V(LG, "newlong")], "mc-new-choose": ["From the page of a macro: which button", V(RZ, "newchoose")],
      "mc-store": ["Storing", V(RZ, "storing")], "mc-store-check": ["Reading it back", V(RZ, "checking")], "mc-store-button": ["The button", V(RZ, "binding")], "mc-store-kept": ["The mouse did not keep it", V(RZ, "kept")], "mc-store-kept-3": ["Three times in a row", V(RZ, "kept3")], "mc-store-pulled": ["Unplugged meanwhile", V(RZ, "pulled")], "mc-store-button-failed": ["The button did not take it", V(RZ, "nobutton")] },
    "Macros in the mouse: on a button": { "mc-button": ["Choose a macro", B(RZ, "pick")], "mc-button-has": ["It has one", B(RZ, "has")], "mc-button-wait": ["Waiting for the mouse", B(RZ, "wait")], "mc-button-failed": ["Not confirmed", B(RZ, "failed")], "mc-button-logi": ["Logitech", B(LG, "has")], "mc-button-action": ["It has an action, which goes", B(RZ, "action")], "mc-button-both": ["Its macro presses the key of an action", B(RZ, "both")] }
  });
  /* "Delete…" opens the dialog. */
  document.addEventListener("click", e => { const t = e.target.closest && e.target.closest('[data-fx="mac::del:"]'); if (!t) return; e.stopImmediatePropagation(); S.dialog = { kind: "in-macro-del", dev: S.dev }; render(); }, true);
  return { on: () => !!at() };
})();
