/* Report that it works: the row on a device page, the button after a check, and its page. Loaded after check.js, whose hooks it wraps; it
   draws only while a scene of this file is open (S.f.rep), so every approved scene is as before.
   Approved 2026-12-24 by the coordinator, under the owner's delegation. Notes: NOTES.md, "Report that it works".
   The text is dc_api::works's (crates/dc-api/src/works); values are made up. */
const REP = (() => {
  const TITLE = "Report that it works", TELL = "Tell us";
  const CONFIRMED = {
    none: ["Nobody has confirmed this yet", "Does it work for you? " + TELL],
    one: ["Confirmed by 1 owner", "On Linux. Does it work for you too? " + TELL],
    many: ["Confirmed by 3 owners", "On Linux and Windows. Does it work for you too? " + TELL],
    part: ["Partly confirmed by 1 owner", "On Linux, its lights only. Does it work for you too? " + TELL]
  };
  const GROUPS = ["Connecting", "Battery", "Noise control", "Sound", "Buttons and gestures", "Wearing detection", "Connections"];
  const ANSWERS = ["Works", "Does not work", "Not tried"], SAID = { "Works": "works", "Does not work": "does not work", "Not tried": "not tried" };
  const LEAD = "What did you try on this device? Choose only what you saw yourself.";
  const HINT = "Choose Works or Does not work for at least one line.";
  const FOOT = "Device Center sends nothing. Your browser opens a form on GitHub with this text in it; you read it there and send it yourself, with your GitHub account. What you send there is public. " +
    "There is no name, address or serial number in it. If something does not work, save the report of the check and attach it there.";
  const NOTE = {
    opening: "Opening your browser…",
    opened: "Your browser should show the form now. Nothing is sent until you send it there. If it did not open, copy the text.",
    nobrowser: ["No browser opened. Copy the text and paste it into a new issue at github.com/DevanshChoubey/device-center/issues.", "err"],
    copied: "Copied. Paste it into a new issue at github.com/DevanshChoubey/device-center/issues."
  };
  const REPLAY = "This is a recording, not a real device, so there is nothing to report.";
  const P = { view: "device", dev: "oppo" }, R = f => ({ ...P, sub: "check", f: { chk: "well", ...f } });
  const TRIED = { "rep.Connecting": "Works", "rep.Battery": "Works", "rep.Noise control": "Works", "rep.Sound": "Does not work" };
  const STATES = {
    "report-page-none": ["Device page: nobody yet", { ...P, f: { chk: "row", rep: "none" } }],
    "report-page-one": ["Device page: one owner", { ...P, f: { chk: "row", rep: "one" } }],
    "report-page-many": ["Device page: three owners", { ...P, f: { chk: "row", rep: "many" } }],
    "report-page-part": ["Device page: only a part", { ...P, f: { chk: "row", rep: "part" } }],
    "report-button": ["After a check: all is well", R({ rep: "button" })],
    "report-button-failed": ["After a check: a step failed", R({ chk: "failed", rep: "button" })],
    "report-form": ["Nothing chosen yet", R({ rep: "form" })],
    "report-chosen": ["Chosen", R({ rep: "form", ...TRIED })],
    "report-opening": ["Opening the browser", R({ rep: "opening", ...TRIED })],
    "report-opened": ["The browser was opened", R({ rep: "opened", ...TRIED })],
    "report-nobrowser": ["No browser opened", R({ rep: "nobrowser", ...TRIED })],
    "report-copied": ["Copied", R({ rep: "copied", ...TRIED })],
    "report-nameless": ["The model is not known", R({ chk: "failed", rep: "form", "rep.nameless": "1", "rep.Connecting": "Works" })],
    "report-recording": ["A recording", R({ rep: "recording" })]
  };
  const at = () => FX() && S.f && S.f.rep;
  const said = g => S.f["rep." + g] || "Not tried";
  const go = (k, label, cls, off) => `<button class="btn ${cls || ""}" ${off ? "disabled style=\"opacity:.4\"" : `data-fx="${k}"`}>${label}</button>`;
  const seg = g => `<span class="seg" role="radiogroup" aria-label="${g}">${ANSWERS.map(a => `<button class="${said(g) === a ? "on" : ""}" data-fx="rep.${g}::${a}">${a}</button>`).join("")}</span>`;
  const text = () => {
    const nameless = S.f["rep.nameless"];
    return `Brand and model: ${nameless ? "not known, please write it in the form" : "OnePlus Nord Buds 4"}\nProduct id: ${nameless ? "not known" : "22D9:2A3B"}\nFirmware: 1.2.3.4\nDevice Center: 0.1.25\n` +
      `System: macOS 15.2 (aarch64)\nConnection: Bluetooth\nWhat was tried:\n${GROUPS.map(g => `- ${g}: ${SAID[said(g)]}`).join("\n")}`;
  };
  function page() {
    const k = at(), head = `<div class="home-head chk-head"><h1>${TITLE}</h1></div>`;
    if (k === "recording") return `${head}<div class="banner info">${I.info}<span class="grow"><b>${REPLAY}</b></span></div><div class="chk-actions">${go("rep::button", "Back to the check")}</div>`;
    const tried = GROUPS.some(g => said(g) !== "Not tried"), note = NOTE[k] || (tried ? "" : HINT), [line, cls] = Array.isArray(note) ? note : [note, ""];
    return `${head}<p class="chk-lead">${LEAD}</p>
      <div class="group">${GROUPS.map(g => fr(g, "", seg(g))).join("")}</div>
      <div class="chk-actions">${go("rep::opened", "Open the form in the browser", "primary", !tried || k === "opening")}${go("rep::copied", "Copy", "", !tried)}${go("rep::button", "Back to the check")}</div>
      ${line ? `<div class="chk-note ${cls}">${line}</div>` : ""}
      <div class="group-title">What goes into the form</div><div class="group"><div class="chk-text">${text()}</div></div><p class="footnote">${FOOT}</p>`;
  }
  /* The hooks of check.js, wrapped. */
  const was = { row: CHK.row, page: CHK.page };
  CHK.row = () => {
    const c = at() && CONFIRMED[at()];
    return (c ? row({ title: c[0], sub: c[1], link: true, act: "check" }) : "") + was.row();
  };
  CHK.page = name => {
    if (!at() || CONFIRMED[at()]) return was.page(name);
    if (at() !== "button") return page();
    const old = was.page(name), mine = cls => go("rep::form", TITLE, cls);
    /* When all is well there is nothing to send to a helper: this button comes first. */
    return S.f.chk === "well" ? old.replace('<div class="chk-actions">', `<div class="chk-actions">${mine("primary")}`).replace('class="btn primary" data-fx="chk:saved"', 'class="btn " data-fx="chk:saved"')
      : old.replace("Check again</button>", `Check again</button>${mine("")}`);
  };
  CHK.scenes["Report that it works"] = STATES;
  return { STATES };
})();
