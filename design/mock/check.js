/* Check my device: the row on every device page and in Settings, and its page. Loaded before the main script of index.html, which
   calls it only while a scene of this file is open, so every approved scene is as before.
   Approved 2026-12-23 by the coordinator, under the owner's delegation. Notes: NOTES.md, "Check my device".
   The reports are shortened from dc_api::check's (crates/dc-api/src/check); values are made up. */
const CHK = (() => {
  const ROW = { title: "Check my device", sub: "When something does not work: finds the step that fails and writes a report" };
  const HEAD = "Device Center 0.1.20, macOS 15.2 (aarch64)\nFamily: OnePlus, OPPO and realme\n";
  const SERVICE = "4. Service found: ok, serial service 0000079a-d102-11e1-9b23-00025b00a5a5: channel 15; the number was one this computer had kept, not asked fresh\n";
  const START = "STEPS\n1. Bluetooth permission: ok, allowed\n2. Bluetooth is on: ok, on\n3. Paired and connected: ok, paired and connected\n";
  const REST = (bytes, answered, model) => `5. Channel opened: ok, after 0.30 s\n6. First byte from the device: ok, 0.04 s after opening; ${bytes} bytes\n7. Questions answered: ok, ${answered}\n8. Model named: ${model}\n9. How the connection ended: ok, it is still open\n10. Connections tried: 1, the device answered on 1`;
  const WELL = "All is well: the device answered and its settings could be read.";
  const NAMELESS = "The device answers, but it never said which model it is.";
  const TEXT = {
    well: `${WELL}\n\n${HEAD}Model: Nord Buds 4\nFirmware: 1.2.3.4\nThe check took 1.50 s\n\n${START}${SERVICE}${REST(261, "17 of 17", "ok, Nord Buds 4")}`,
    failed: `${NAMELESS}\n\n${HEAD}Model: not known\nFirmware: 1.2.3.4\nThe check took 10.20 s\n\n${START}${SERVICE}${REST(84, "6 of 10", "FAILED, the device did not say it")}`,
    computer: "Bluetooth works on this computer.\n\nDevice Center 0.1.20, macOS 15.2 (aarch64)\nThe check took 0.05 s\n\nSTEPS\n1. Bluetooth permission: ok, allowed\n2. Bluetooth is on: ok, on\n3. Paired devices: 2, connected: 1"
  };
  const P = { view: "device", dev: "oppo" }, C = f => ({ ...P, sub: "check", f: { chk: f } });
  const STATES = {
    "check-page": ["The row on a device page", { ...P, f: { chk: "row" } }],
    "check-page-lost": ["The row on a page without settings", { ...P, f: { chk: "row", "conn.oppo": "down" } }],
    "check-running": ["Checking", C("running")], "check-well": ["All is well", C("well")], "check-failed": ["A step failed", C("failed")],
    "check-saved": ["Saved", C("saved")], "check-copied": ["Copied", C("copied")], "check-notsaved": ["Could not be saved", C("notsaved")],
    "check-settings": ["The row in Settings", { view: "settings", f: { chk: "row" } }],
    "check-choose": ["From Settings: which device", { view: "settings", sub: "check", f: { chk: "choose" } }],
    "check-choose-none": ["From Settings: no devices", { view: "settings", sub: "check", f: { chk: "none" } }],
    "check-computer": ["From Settings: this computer only", { view: "settings", sub: "check", f: { chk: "computer" } }]
  };
  const at = () => FX() && S.f && S.f.chk;
  const go = (k, label, cls) => `<button class="btn ${cls || ""}" data-fx="chk:${k}">${label}</button>`;
  const link = (title, sub, k, icon) => `<div class="row link ${icon ? "" : "noicon"}" role="button" tabindex="0" data-fx="chk:${k}">${icon || ""}<span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub">${sub}</span>` : ""}</span>${I.chev}</div>`;
  /* The report as it is, in the app's own font: it has no other, and the text does not count on one. */
  const report = k => `<div class="group-title">Report</div><div class="group"><div class="chk-text">${TEXT[k]}</div></div>
    <p class="footnote">The report has no names, addresses or serial numbers in it. Device Center sends it to nobody: save or copy it, then send it to the person who helps you.</p>`;
  const done = (k, well, line, note) => `<div class="banner ${well ? "info" : "warn"}">${well ? I.info : I.warn}<span class="grow"><b>${line}</b></span></div>
    <div class="chk-actions">${go("saved", "Save report", "primary")}${go("copied", "Copy report")}${go("running", "Check again")}</div>${note ? `<div class="chk-note ${note[1] || ""}">${note[0]}</div>` : ""}${report(k)}`;
  function page(name) {
    const k = at(), head = `<div class="home-head chk-head"><h1>Check my device</h1></div>`;
    switch (k) {
      case "choose": case "none": return `${head}
        <p class="chk-lead">${k === "none" ? "No device is paired with this computer, or the system does not show them to Device Center." : "Which device does not work?"}</p>
        ${k === "none" ? "" : `<div class="group">${[["Trail Buds", "OnePlus Nord Buds 4"], ["Studio Cans", "WH-1000XM4"], ["Basilisk V3 Pro", "Mouse"]].map(([n, m]) => link(n, m, "running")).join("")}</div>`}
        <div class="group-title"> </div><div class="group">${link("Check this computer's Bluetooth", "When the device is not listed", "computer")}</div>`;
      case "computer": return head + done("computer", true, "Bluetooth works on this computer.");
      case "running": return `${head}<div class="group"><div class="status-line"><span class="spin-s"></span><span>Checking ${name}… This takes up to 30 seconds. Nothing on it is changed.</span></div></div>`;
      case "well": return head + done("well", true, WELL);
      case "saved": return head + done("failed", false, NAMELESS, ["Saved in your Downloads folder as device-center-check-2026-12-23.txt."]);
      case "copied": return head + done("failed", false, NAMELESS, ["Copied. Paste it into a message."]);
      case "notsaved": return head + done("failed", false, NAMELESS, ["The report could not be saved in your Downloads folder. Copy it instead.", "err"]);
      default: return head + done("failed", false, NAMELESS);
    }
  }
  return {
    on: () => !!at(), open: () => S.sub === "check" && !!at(), page,
    row: () => at() ? row({ ...ROW, link: true, act: "check" }) : "",
    /* In the place of the "Diagnostics log" row, which opened nothing. */
    settings: old => at() ? row({ ...ROW, link: true, act: "check" }) : old,
    bar: d => `<button class="back" data-go="home">${I.back}Home</button><button class="back in-up" data-go="${d ? "dev:" + d.id : "settings"}">${I.back}<span>${d ? d.name : "Settings"}</span></button>`,
    start: () => { S.f = { ...S.f, chk: S.view === "settings" ? "choose" : "running" }; S.sub = "check"; },
    scenes: { "Check my device": STATES }
  };
})();
