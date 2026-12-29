/* "Try it", "Send" and the settings that came off the closed lists. Asked for by the owner on 2026-12-26 ("Build all three").
   Loaded after inputs.js, whose rows, groups and device pages it uses; it is called only while a scene of this file is open, so every
   approved scene is as before. Values are made up. Notes: NOTES.md, "Try it, Send and nine settings".
   S.f.try: "row" | "start" | "none" | "sending" | "ask" | "back" | "no" | "late" | "yes" | "nottaken" | "stuck" | "other" | "crash" | "crashback" | "crashstuck" | "open" | "close"
   S.f.send: "" | "chosen" | "wait" | "sent" | "failed"        S.f.nine: which part of the third list a page shows. */
const TRY = (() => {
  const KEYS = "trykeys", MOUSE = "trysend", VIAL = "ninevial", SIDE = "nineside", SAVE = "ninesave", TURN = "nineturn", OFF = "nineoffice", GLIGHT = "ninelights";
  const kb = { kind: "keyboard", by: "cable", tone: "#3a9fd0", noBattery: "The battery can't be read by cable.", zones: {}, effects: [], speeds: 0 };
  const FULL = ["static", "breathing", "spectrum", "wave", "reactive"];
  const devices = {
    [KEYS]: { ...kb, name: "MonsGeek M1 V5 TMR", zones: { keys: ["breathing", "none", 2] }, effects: FULL, speeds: 4,
      vals: { profile: "0", "sleep.lr": "120", "sleep.lb": "120", "sleep.dr": "1680", "sleep.db": "1680", swap: "off", debounce: "5", poll: "1000", "bri.keys": "75", map: "-", depth: "-" } },
    [MOUSE]: { name: "SteelSeries Aerox 3 Wireless", kind: "mouse", by: "receiver", tone: "#ff6a3d", pct: 65, zones: {}, effects: [], speeds: 0,
      dpi: { min: 100, max: 18000, step: 100, stages: 5 }, vals: { dpi: "800", stages: "800@0", poll: "1000", sleep: "300", map: "-" } },
    [VIAL]: { ...kb, name: "Hobby Board", tone: "#5b8def", layers: 4, zones: {}, vals: { map: "k1=F5", layout: "0", tap: "200", permissive: "off" } },
    [SIDE]: { ...kb, name: "MonsGeek FUN60 Ultra", zones: { keys: ["static", "ff9500", 2], sides: ["static", "2f6bff", 2] }, effects: FULL, speeds: 4,
      vals: { "bri.keys": "75", "bri.sides": "75", sleep: "600" } },
    [SAVE]: { name: "SteelSeries Rival 3 Gen 2", kind: "mouse", by: "cable", tone: "#ff6a3d", dpi: { min: 200, max: 8500, step: 100, stages: 5 }, zones: {}, effects: [], speeds: 0,
      vals: { dpi: "1600", stages: "800,1600,3200@1", poll: "500", sleep: "300", map: "-" } },
    [TURN]: { name: "VXE R1 PRO", kind: "mouse", by: "receiver", tone: "#ff6a3d", pct: 80, dpi: { min: 50, max: 26000, step: 50, stages: 8 }, zones: {}, effects: [], speeds: 0,
      vals: { dpi: "1600", stages: "400,800,1600,3200@2", poll: "1000", sleep: "300", map: "-" } },
    [OFF]: { name: "Logitech MX Keys S", kind: "keyboard", by: "receiver", tone: "#3a9fd0", pct: 75, office: true, zones: {}, effects: [], speeds: 0, vals: { fn: "off", keylight: "automatic" } },
    [GLIGHT]: { ...kb, name: "Logitech G PRO X TKL", tone: "#5b8def", zones: {}, vals: { sleep: "600" } }
  };
  const at = () => FX() && S.f && S.f.try, nine = () => FX() && S.f && S.f.nine, send = () => FX() && S.f ? S.f.send : undefined;
  const go = (k, label, cls) => `<button class="btn ${cls || ""}" data-fx="try:${k.includes(":") ? k : ":" + k}">${label}</button>`;
  const busy = t => `<div class="group"><div class="status-line" role="status"><span class="spin-s"></span><span>${t}</span></div></div>`;
  const note = (k, t) => `<div class="banner ${k}" role="status">${k === "warn" ? I.warn : I.info}<span class="grow">${t}</span></div>`;
  const acts = b => `<div class="chk-actions">${b.join("")}</div>`;

  /* ---------- Try it: the page ---------- */
  const T = { title: "Colour of the light", old: "breathing, speed 2 of 4", now: "one colour, blue" };
  const head = `<div class="home-head chk-head"><h1>Try it: colour of the light</h1></div>`;
  const REPORT = `TRY IT\nResult: yes, it worked\n\nDevice Center 0.1.30, Linux (x86_64)\nModel: MonsGeek M1 V5 TMR (3151:5030, model 4211)\nFirmware: 5.01\nSetting: colour of the light\nNot certain: the sources disagree on the number for one colour, 7 or 8\n\nBefore: 87 02 02 03 08 FF 95 00\nSent: 07 01 02 03 07 00 00 FF\nAnswered: 87 01 02 03 07 00 00 FF\nThe person said: yes, after 9 s\nPut back: no, it was kept`;
  const REPORT_NO = REPORT.replace("yes, it worked", "no, it did not work").replace("yes, after 9 s", "no, after 12 s").replace("no, it was kept", "yes; read again: 87 02 02 03 08 FF 95 00");
  const REPORT_NOT = REPORT.replace("yes, it worked", "the keyboard did not take it").replace("Answered: 87 01 02 03 07 00 00 FF", "Answered: 87 02 02 03 08 FF 95 00").replace("The person said: yes, after 9 s", "The person was not asked").replace("no, it was kept", "yes; read again: 87 02 02 03 08 FF 95 00");
  const report = (t, no) => `<div class="group-title">Report</div><div class="group"><div class="chk-text">${t}</div></div>
    <p class="footnote">It has no names, addresses or serial numbers in it. Device Center sends it to nobody. If you send it to us, it helps to ${no ? "find out how this model is set" : "open this setting for everybody with this model"}.</p>`;
  const files = first => [go("saved", "Save report", first ? "primary" : ""), go("copied", "Copy report")];
  const backTo = `<button class="btn" data-go="dev:${KEYS}">Back to the device</button>`;
  const step = (n, t, s) => `<div class="row noicon"><span class="try-no" aria-hidden="true">${n}</span><span class="row-main"><span class="row-title">${t}</span><span class="row-sub">${s}</span></span></div>`;
  const start = none => `${head}<p class="chk-lead">You can find out on your own keyboard whether Device Center can set this. No harm from it is known on this keyboard or one like it.</p>
    ${fgrp("What is not certain", [`<div class="row noicon"><span class="row-main"><span class="row-sub">On some keyboards the number 7 means one colour and 8 all colours in turn, on others it is the other way round. Which of the two this model uses is not known for certain.</span></span></div>`])}
    ${fgrp("What will happen", [step(1, "The old value is saved", none ? "" : `The keyboard says: ${T.old}. That is kept on this computer.`).replace(none ? '<span class="row-sub"></span>' : "\0", ""),
      step(2, "One change is sent", "All keys are to shine in one colour: blue, or red if they are blue already."),
      step(3, "The device is asked whether it has it", "If not, the old value goes back at once."),
      step(4, "You say whether it worked", "You have 30 seconds. Without a yes the old value goes back, also when you leave this page or close Device Center.")])}
    ${none ? `${note("warn", "<b>It can't be tried now.</b> The keyboard did not say what its light does, so there would be nothing to put back. Nothing was sent.")}${acts([go("start", "Ask it again"), backTo])}`
      : acts([go("sending:ask:", "Try it", "primary"), `<button class="btn" data-go="dev:${KEYS}">Cancel</button>`])}
    <p class="footnote">If the cable or the computer fails in the middle, Device Center offers to put the old value back the next time it starts.</p>`;
  const ask = () => `${head}${fgrp("Did it work?", [`<div class="row noicon"><span class="row-main"><span class="row-title">Do all keys shine in one colour, blue or red, without changing?</span><span class="row-sub">The device says that it has the new value. Only you can see whether it does what it should.</span></span></div>`,
      `<div class="status-line" role="timer"><span>The old value goes back in 21 seconds.</span></div>`])}
    ${acts([go("yes", "Yes, keep it"), go("back:no:", "No, put it back")])}
    <p class="footnote">Not sure? Choose No. You can try it again.</p>`;
  const pages = {
    start: () => start(false), none: () => start(true),
    sending: () => `${head}${busy("Saving the old value, sending the change and asking the device…")}<p class="footnote">Leave the device connected.</p>`,
    ask,
    back: () => `${head}${busy("Putting the old value back…")}<p class="footnote">Leave the device connected.</p>`,
    no: () => `${head}${note("info", `<b>The old value is back.</b> The keyboard says: ${T.old}.`)}${acts([go("other", "Try the other number", "primary"), ...files(false), backTo])}${report(REPORT_NO, 1)}`,
    late: () => `${head}${note("info", `<b>No answer in 30 seconds, so the old value is back.</b> The keyboard says: ${T.old}.`)}${acts([go("start", "Try it again", "primary"), backTo])}`,
    nottaken: () => `${head}${note("warn", `<b>The keyboard did not take the change.</b> It was asked again and has its old value: ${T.old}.`)}${acts([go("other", "Try the other number", "primary"), ...files(false), backTo])}${report(REPORT_NOT, 1)}`,
    yes: () => `${head}${note("info", "<b>It works, and it stays.</b> You can now choose a colour on the page of this keyboard. This counts for every keyboard of this model with this firmware on this computer. After an update of the firmware it is closed again.")}${acts([`<button class="btn primary" data-go="dev:${KEYS}">Back to the device</button>`, ...files(false)])}${report(REPORT)}`,
    saved: () => pages.yes().replace(`<div class="group-title">Report`, `<div class="chk-note">Saved in your Downloads folder as device-center-try-2026-12-26.txt.</div><div class="group-title">Report`),
    stuck: () => `${head}${note("warn", `<b>The old value is not back yet.</b> It may still have the value that was tried: one colour. The device does not answer. Connect it again, then put the old value back.`)}${acts([go("back:no:", "Put it back", "primary"), ...files(false)])}
      <p class="footnote">The old value is kept on this computer until the device says that it has it again. It was: ${T.old}.</p>`,
    other: () => start(false).replace("On some keyboards the number 7 means one colour and 8 all colours in turn, on others it is the other way round. Which of the two this model uses is not known for certain.", "The first number did not work. Now the other one is sent.")
  };
  /* The number that says where a key counts as let go: one key, F, which the trial itself does not use. The same pages with these words. */
  const LET = [["Try it: colour of the light", "Try it: number for letting go"], [T.old, "2.8 mm for F"],
    ["No harm from it is known on this keyboard or one like it.", "Use the mouse for the buttons here."],
    ["On some keyboards the number 7 means one colour and 8 all colours in turn, on others it is the other way round. Which of the two this model uses is not known for certain.", "The number says where a key counts as let go on its way up. The sources disagree on whether it counts from the top or from the bottom."],
    ["All keys are to shine in one colour: blue, or red if they are blue already.", "F gets 1.0 mm. No other key changes. The key may repeat or stay pressed until the old value is back."],
    ["You have 30 seconds. Without a yes the old value goes back, also when you leave this page or close Device Center.", "You have 30 seconds, and need no key for it. The old value goes back in any case. A yes opens the setting for you."],
    ["Do all keys shine in one colour, blue or red, without changing?", "Did F go on typing until it was nearly all the way up?"],
    ["The device says that it has the new value. Only you can see whether it does what it should.", "Open a place where you can type. Hold F all the way down until it repeats, then let it up slowly. If F stays pressed, choose No with the mouse, or wait."],
    ["You can now choose a colour on the page of this keyboard.", "On this keyboard it seems to count from the top. F has its old value again. You can now change the number for one key at a time on the page \"Key depth\"."], ["one colour. The device", "1.0 mm for F. The device"], ["It works, and it stays.", "It works, and it is open now."], ["Yes, keep it", "Yes, it worked"], ["No, put it back", "No, it did not"]];
  /* The dead zone at the top. One can only feel it on a key that would react sooner, so F gets a light touch together with it; both go back. */
  const TOPZ = [["Try it: colour of the light", "Try it: dead zone at the top"], [T.old, "2.0 mm and a dead zone of 0 mm for F"],
    ["No harm from it is known on this keyboard or one like it.", "Use the mouse for the buttons here."],
    [LET[3][0], "By a reading of the maker's app, keyboards with newer firmware have it. In the firmware itself it was found on one other model only, and nobody is known to have tried it."],
    [LET[4][0], "F is to react at 0.3 mm and to ignore the first 1.0 mm. No other key changes. The key may repeat or stay pressed until the old values are back."],
    [LET[5][0], LET[5][1]], [LET[6][0], "Did F type nothing at a light touch, and only further down?"],
    [LET[7][0], "Open a place where you can type. Press F very slowly. Without the dead zone it would type at the lightest touch. If F stays pressed, choose No with the mouse, or wait."],
    [LET[8][0], "F has its old values again. You can now change this for one key at a time on the page \"Key depth\"."], ["one colour. The device", "0.3 mm and a dead zone of 1.0 mm for F. The device"], ["It works, and it stays.", "It works, and it is open now."], ["Yes, keep it", "Yes, it worked"], ["No, put it back", "No, it did not"]];
  for (const [id, WORDS] of [["let", LET], ["top", TOPZ]]) for (const k of ["start", "sending", "ask", "back", "no", "late", "yes", "stuck"]) pages[id + k] = () => WORDS.reduce((s, [a, b]) => s.replaceAll(a, b), pages[k]()).replace(/<div class="group-title">Report[\s\S]*$/, "").replace(/<button class="btn[^"]*" data-fx="try:[^"]*">(Try the other number|Save report|Copy report)<\/button>/g, "").replaceAll('data-fx="try:sending:ask:', `data-fx="try:${id}sending:${id}ask:`).replaceAll('data-fx="try:back:no:', `data-fx="try:${id}back:${id}no:`).replaceAll('data-fx="try::', `data-fx="try::${id}`);

  /* A trial that was cut off: on Home and on the page of the device, until it is settled. */
  const crash = () => ({
    crash: note("warn", `<b>A trial on MonsGeek M1 V5 TMR was not finished.</b> The colour of the light may still have the value that was tried. Put the old value back? <span class="try-acts">${go("crashback:row:", "Put it back", "small primary")}${go("row", "Leave it as it is", "small")}</span>`),
    crashback: note("info", `<b>Putting the old value back…</b> MonsGeek M1 V5 TMR, colour of the light.`),
    crashstuck: note("warn", `<b>The old value of MonsGeek M1 V5 TMR is not back yet.</b> It is the colour of the light. The device does not answer. Connect it again, then put the old value back. <span class="try-acts">${go("crashback:row:", "Put it back", "small primary")}${go("row", "Leave it as it is", "small")}</span>`)
  })[at()] || "";
  /* On the page of the device. */
  const tryRow = `<div class="row noicon"><span class="row-main"><span class="row-title">${T.title}</span><span class="row-sub">It is not certain how to set it on this model. Find out on your keyboard: the old value goes back unless you say that it worked.</span></span><button class="btn small" data-fx="try::start" data-sub="try">Try it…</button></div>`;
  const endRows = [["Number for letting go", "letstart"], ["Dead zone at the top", "topstart"]].map(([t, to]) => tryRow.replace(T.title, t).replace("try::start", "try::" + to));
  const openRow = `<div class="row noicon"><span class="row-main"><span class="row-title">${T.title}</span><span class="row-sub">Opened by you, for every keyboard of this model with firmware 5.01.</span></span><button class="btn small" data-fx="try::close">Close it again</button></div>`;
  const closed = `<div class="status-line" role="status">Closed again. The device keeps the value it has.</div>`;

  /* ---------- Send: a device that never says how it is set ---------- */
  const ROWS = [["Polling rate", "How often the mouse reports to the computer, in times a second", ["125", "250", "500", "1000"], "500", "500 a second"],
    ["Sleep when not used", "Minutes until it sleeps", ["1", "5", "10", "20"], "", ""],
    ["Dims its lights", "Seconds without use until they get dark", ["Never", "30", "60", "300"], "", ""]];
  const sendRow = ([title, sub, all, pick, say], i) => { const st = i ? "" : send(), on = st === "chosen" || st === "wait";
    const line = !st || st === "chosen" ? "" : st === "wait" ? fwait(`Sending ${say}…`)
      : st === "sent" ? `<div class="status-line" role="status">Sent at 14:32: ${say}. The mouse does not say whether it took it.</div>`
      : `<div class="status-line err" role="status">Could not be sent: the receiver is unplugged. ${fbtn("Try again", "send:wait:sent:")}</div>`;
    return `<div class="row noicon side"><span class="row-main"><span class="row-title">${title}</span>${sub ? `<span class="row-sub">${sub}</span>` : ""}</span></div>
      <div class="f-pick try-send"><span class="chips">${all.map(v => `<button class="chip" aria-label="${title}: ${v}" aria-pressed="${on && v === pick}" ${st === "wait" ? "disabled" : ""} data-fx="send::chosen">${v}</button>`).join("")}</span><button class="btn small primary" aria-label="Send ${title}" ${st === "chosen" && !i ? "" : "disabled"} data-fx="send:wait:sent:">Send</button></div>${line}`; };
  const sendPage = () => `${note("info", "<b>This mouse never says how it is set.</b> Choose a value and send it. Device Center can't check whether the mouse took it, and shows no value as the one it has.")}
    ${ROWS.map((r, i) => fgrp(["Connection", "Power", "Lighting"][i], [sendRow(r, i)])).join("")}
    <p class="footnote">There is no old value to put back, because the mouse does not tell it. As far as we know, nobody has tried these changes on this model yet.</p>`;

  /* A headset with a dongle that never answers: the same rows, and its dial, which it does say. */
  const HEAD = "hsold", VOICE = levels => ["Microphone", "Hear your own voice", "Also called sidetone or microphone monitoring", levels], FOUR = ["Off", "Low", "Medium", "High"], TEN = "12345678910".match(/10|\d/g);
  const MICL = max => ["Microphone", "Microphone level", "", TEN.slice(0, max)], FILTER = ["Microphone", "Noise filter", "Keeps sounds around you out of your microphone", FOUR], LINE = ["Line-out", "Used for", "Speakers, or a mix for a stream", ["Speakers", "Stream"]];
  const HROWS = [VOICE(FOUR), MICL(7), ["Microphone", "Light of the muted microphone", "", FOUR], ["Calls", "Game sound during a call", "What the game does while a call over Bluetooth is on", ["Mixed", "Lower", "Muted"]], ["When it is switched on", "Bluetooth", "", ["Off", "On"]],
    ["Power", "Turn off when not used", "Minutes until an unused headset switches itself off", ["Never", "10", "30", "60", "90"]]];
  /* These say the rest: the same rows below their own page. */
  const BESIDE = { hselite: [VOICE(FOUR), MICL(10), FILTER, LINE], hsgamebuds: [VOICE(FOUR), MICL(10)] };
  const hrows = all => [...new Set(all.map(r => r[0]))].map(g => fgrp(g, all.filter(r => r[0] === g).map(([, t, s, v]) => sendRow([t, s, v, "", ""], 1)))).join("");
  const hnote = t => note("info", `<b>${t}</b> Choose a value and send it. Device Center can't check whether the headset took it, and shows no value as the one it has.`);
  const HEND = `<p class="footnote">There is no old value to put back, because the headset does not tell it. Changes are sent only while the headset is on.</p>`;
  const besidePage = (d, was) => was + hnote("This headset does not say everything it is set to.") + hrows(BESIDE[d.id]) + HEND;
  /* Ten bands for a headset that never tells them: all in one frame, one button for the ten. */
  const FOUR4 = "hsnova4", HZ = ["31 Hz", "62 Hz", "125 Hz", "250 Hz", "500 Hz", "1 kHz", "2 kHz", "4 kHz", "8 kHz", "16 kHz"];
  const bandsAt = () => FX() && S.f ? S.f.bands || "" : "";
  const sendBands = () => { const st = bandsAt(), set = st ? [3, 2, 1, 0, 0, 0, -1, 0, 1, 2] : HZ.map(() => 0), db = v => `${v > 0 ? "+" : ""}${v} dB`;
    const line = st === "wait" ? fwait("Sending ten bands…") : st === "sent" ? `<div class="status-line" role="status">Sent at 14:32: ${set.map(v => (v > 0 ? "+" : "") + v).join(", ")} dB. The headset does not say whether it took them.</div>`
      : st === "failed" ? `<div class="status-line err" role="status">Could not be sent: the headset is off. ${fbtn("Try again", "bands:wait:sent:")}</div>` : "";
    return fgrp("Equalizer in the headset", [`<div class="row noicon"><span class="row-main"><span class="row-title">Ten bands, sent together</span><span class="row-sub">They start at 0 dB here. That is not what the headset has: it can't tell. Sending replaces the equalizer it has now.</span></span><button class="btn small primary" aria-label="Send the ten bands" ${st === "wait" ? "disabled" : ""} data-fx="bands:wait:sent:">Send</button></div>${line}`,
      ...HZ.map((h, i) => fr(h, "", `<span class="row-value">${db(set[i])}</span>`) + `<div class="slider-row"><input type="range" min="-12" max="12" step="0.5" value="${set[i]}" aria-label="${h}" aria-valuetext="${db(set[i])}" ${st === "wait" ? "disabled" : ""}></div>`)]); };
  const FROWS = [VOICE(FOUR), MICL(7), ["Microphone", "Light of the muted microphone", "", FOUR], ["Power", "Turn off when not used", "Minutes until an unused headset switches itself off", ["Never", "10", "30", "60", "90"]]];
  const fourPage = was => { const a = was.indexOf('<div class="group-title">'), end = was.lastIndexOf('<p class="footnote">');
    return was.slice(0, a) + hnote("This headset never says what it is set to.") + hrows(FROWS) + was.slice(a, end) + sendBands() + HEND; };
  const headPage = was => { const at = was.indexOf('<div class="group-title">'), end = was.lastIndexOf('<p class="footnote">');
    return was.slice(0, at) + hnote("This headset never says what it is set to.") + hrows(HROWS) + was.slice(at, end) + HEND; };

  /* ---------- Try it on earbuds and headphones: the same pages, with their own words ---------- */
  const BUDS = "hwse", LOUD = "sc-p40i", bgo = go;
  const bhead = `<div class="home-head chk-head"><h1>Try it: equalizer</h1></div>`;
  const BREPORT = `TRY IT\nResult: yes, it worked\n\nDevice Center 0.1.30, Linux (x86_64)\nModel: HUAWEI FreeBuds SE 2\nFirmware: 5.0.0.110\nSetting: equalizer\nNot certain: only one project shows how to choose the presets\n\nBefore: default\nSent: 2B 49: 01 01 09\nAnswered: voices\nThe person said: yes, after 11 s\nPut back: no, it was kept`;
  const bstart = loud => `${loud ? bhead.replace("equalizer", "noise control") : bhead}<p class="chk-lead">You can find out on your own earbuds whether Device Center can set this. No harm from it is known on these earbuds or ones like them.</p>
    ${fgrp("What is not certain", [`<div class="row noicon"><span class="row-main"><span class="row-sub">${loud ? "Only one project shows how to change noise control on this model, and nobody is known to have seen it work." : "Only one project shows how to choose the equalizer presets of this model. No second source confirms it."}</span></span></div>`])}
    ${fgrp("What will happen", [step(1, "The old value is saved", "What the earbuds have now is kept on this computer."), step(2, "One change is sent", loud ? "Noise cancelling is to go on." : "Another of the device's own presets is to be chosen. Turn the volume down first: another equalizer preset can sound louder. Then play some music, so that you can hear it."),
      step(3, "The device is asked whether it has it", "If not, the old value goes back at once."), step(4, "You say whether it worked", "You have 30 seconds. Without a yes the old value goes back, also when you leave this page or close Device Center.")])}
    ${loud ? note("warn", "<b>It can't be tried now.</b> Noise cancelling is on already. Turn it off on the earbuds first, then try again: a trial only ever makes it quieter. Nothing was sent.") : ""}
    ${acts([bgo("sending:ask:", "Try it", "primary"), `<button class="btn" data-go="dev:${loud ? LOUD : BUDS}">Cancel</button>`])}
    <p class="footnote">If the connection or the computer fails in the middle, Device Center offers to put the old value back the next time it starts.</p>`;
  const bpages = {
    start: () => bstart(false), loud: () => bstart(true),
    ask: () => `${bhead}${fgrp("Did it work?", [`<div class="row noicon"><span class="row-main"><span class="row-title">Does your music sound different now?</span><span class="row-sub">The device says that it has the new value. Only you can hear whether it does what it should.</span></span></div>`,
      `<div class="status-line" role="timer"><span>The old value goes back in 21 seconds.</span></div>`])}${acts([bgo("yes", "Yes, keep it"), bgo("no", "No, put it back")])}<p class="footnote">Not sure? Choose No. You can try it again.</p>`,
    no: () => `${bhead}${note("info", "<b>The old value is back.</b> The earbuds say: default.")}${acts([...files(true), `<button class="btn" data-go="dev:${BUDS}">Back to the device</button>`])}${report(BREPORT.replace("yes, it worked", "no, it did not work").replace("yes, after", "no, after").replace("no, it was kept", "yes; read again: default"), 1)}`,
    yes: () => `${bhead}${note("info", "<b>It works, and it stays.</b> You can now choose a preset on the page of this device. This counts for all earbuds of this model with this firmware on this computer. After an update of the firmware it is closed again.")}${acts([`<button class="btn primary" data-go="dev:${BUDS}">Back to the device</button>`, ...files(false)])}${report(BREPORT)}`
  };
  /* Below the settings: what can be tried; once it is open, its values, and the way to close it. */
  const budsPage = was => { const k = at(); if (!k) return was;
    const mine = k === "open" ? fgrp("Opened by you", [chips("Equalizer", "For all earbuds of this model with firmware 5.0.0.110.", ["Default", "Bass", "Treble", "Voices"], "Voices"), `<div class="row noicon"><span class="row-main"><span class="row-sub">The one that is marked is what the device last said it has.</span></span><button class="btn small" data-fx="try::close">Close it again</button></div>`])
      : fgrp("Not certain on this model", [k === "close" ? closed : "", `<div class="row noicon"><span class="row-main"><span class="row-title">Equalizer</span><span class="row-sub">It is not certain how to set it on this model. Find out on your earbuds: the old value goes back unless you say that it worked.</span></span><button class="btn small" data-fx="try::start" data-sub="try">Try it…</button></div>`]);
    const end = was.lastIndexOf('<div class="group-title">'); return was.slice(0, end) + mine + was.slice(end); };

  /* ---------- Try it on a gaming headset: the same pages, for the equalizer that a Nova 5 uses over Bluetooth ---------- */
  const NOVA = "hsnova5", FLAT = "all ten bands at 0 dB";
  const nhead = `<div class="home-head chk-head"><h1>Try it: equalizer for Bluetooth</h1></div>`;
  const NREPORT = `TRY IT\nResult: yes, it worked\n\nDevice Center 0.1.32, Linux (x86_64)\nModel: SteelSeries Arctis Nova 5 or 5X (1038:2232)\nFirmware: headset 1.7, dongle 0.1.22.0\nSetting: equalizer for Bluetooth\nNot certain: no two separate sources say how it is changed\n\nBefore: 0 0 0 0 0 0 0 0 0 0 dB\nSent: -6 -6 -6 0 0 0 0 0 0 0 dB\nAnswered: -6 -6 -6 0 0 0 0 0 0 0 dB\nThe person said: yes, after 14 s\nPut back: no, it was kept`;
  const nback = `<button class="btn" data-go="dev:${NOVA}">Back to the device</button>`;
  const npages = {
    start: () => nstart(""), low: () => nstart("<b>It can't be tried now.</b> The lowest three bands are at -10 dB already, and a trial never makes anything louder. Nothing was sent."),
    ask: () => `${nhead}${fgrp("Did it work?", [`<div class="row noicon"><span class="row-main"><span class="row-title">Does the music from your phone have less bass now?</span><span class="row-sub">The headset says that it has the new value. Only you can hear whether it does what it should.</span></span></div>`,
      `<div class="status-line" role="timer"><span>The old value goes back in 21 seconds.</span></div>`])}${acts([bgo("yes", "Yes, keep it"), bgo("no", "No, put it back")])}<p class="footnote">Not sure? Choose No. You can try it again.</p>`,
    no: () => `${nhead}${note("info", `<b>The old value is back.</b> The headset says: ${FLAT}.`)}${acts([...files(true), nback])}${report(NREPORT.replace("yes, it worked", "no, it did not work").replace("yes, after", "no, after").replace("no, it was kept", "yes; read again: 0 0 0 0 0 0 0 0 0 0 dB"), 1)}`,
    yes: () => `${nhead}${note("info", "<b>It works, and it stays.</b> You can now set each band on the page of this headset. This counts for all headsets of this model with this firmware on this computer. After an update of the firmware it is closed again.")}${acts([`<button class="btn primary" data-go="dev:${NOVA}">Back to the device</button>`, ...files(false)])}${report(NREPORT)}`
  };
  function nstart(why) { return `${nhead}<p class="chk-lead">You can find out on your own headset whether Device Center can set this. No harm from it is known on this headset or one like it.</p>
    ${fgrp("What is not certain", [`<div class="row noicon"><span class="row-main"><span class="row-sub">What this equalizer has can be read. How to change it is not confirmed by a second source, and nobody is known to have seen it work.</span></span></div>`])}
    ${fgrp("What will happen", [step(1, "The old value is saved", "All ten bands are kept on this computer."), step(2, "One change is sent", "The lowest three bands go down by 6 dB, so there is less bass. Nothing gets louder. Play music from your phone over Bluetooth first: this equalizer is not used for the sound of the computer."),
      step(3, "The headset is asked whether it has it", "If not, the old value goes back at once."), step(4, "You say whether it worked", "You have 30 seconds. Without a yes the old value goes back, also when you leave this page or close Device Center.")])}
    ${why ? note("warn", why) : ""}
    ${acts(why ? [nback] : [bgo("ask", "Try it", "primary"), `<button class="btn" data-go="dev:${NOVA}">Cancel</button>`])}
    <p class="footnote">If the headset goes off or the computer fails in the middle, Device Center offers to put the old value back the next time it finds the headset.</p>`; }
  const novaPage = was => { const k = at(); if (!k) return was;
    const mine = k === "open" ? fgrp("Opened by you", [`<div class="row noicon"><span class="row-main"><span class="row-title">Equalizer for Bluetooth</span><span class="row-sub">For all headsets of this model with firmware 1.7.</span></span><button class="btn small" data-fx="try::close">Close it again</button></div>`])
      : fgrp("Not certain on this model", [k === "close" ? closed : "", `<div class="row noicon"><span class="row-main"><span class="row-title">Equalizer for Bluetooth</span><span class="row-sub">It is not certain how to set it on this model. Find out on your headset: the old value goes back unless you say that it worked.</span></span><button class="btn small" data-fx="try::start" data-sub="try">Try it…</button></div>`]);
    const end = was.lastIndexOf('<p class="footnote">'); return was.slice(0, end) + mine + was.slice(end); };

  /* ---------- Nine settings ---------- */
  const link = (title, sub, k) => row({ title, sub, link: true, go: k });
  const chips = (title, sub, all, cur) => `<div class="row noicon side"><span class="row-main"><span class="row-title">${title}</span><span class="row-sub">${sub}</span></span></div><div class="f-pick"><span class="chips">${all.map(v => `<button class="chip" aria-pressed="${v === cur}">${v}</button>`).join("")}</span></div>`;
  const back = (t, on) => fr("Put the original back", t, `<button class="btn small" ${on ? "" : "disabled"}>Put it back</button>`);
  const slide = (title, sub, v, u, min, max) => fr(title, sub, `<span class="row-value">${v} ${u}</span>`) + `<div class="slider-row"><input type="range" min="${min}" max="${max}" value="${v}" aria-label="${title}" aria-valuetext="${v} ${u}"></div>`;
  const PALETTE = { ff3b30: "Red", ff9500: "Orange", "34d058": "Green", "2f6bff": "Blue", ffffff: "White" };
  const extra = {
    [VIAL]: () => fgrp("Knobs", [link("What each knob does", "2 knobs, in 4 layers. Nothing is changed here", "sub:nine-knob")])
      + fgrp("Layout", [chips("Backspace", "Which keys are soldered or plugged in. It only tells programs which drawing fits.", ["One key", "Two keys"], "One key"), back("It was: one key.", false)])
      + fgrp("Tapping and holding", [slide("Tap or hold", "A key held longer than this counts as held", 200, "ms", 100, 500), fr("Hold sooner", "A key counts as held when another one is pressed and let go meanwhile", fsw(false, "", "Hold sooner")), back("It was 175 ms.", true)]),
    [SAVE]: () => fgrp("Keep in the mouse", [fr("Keep these changes", "This mouse forgets them when it is unplugged. Everything it has now is kept, also what another program set.", nine() === "saved" ? "" : `<button class="btn small" data-act="nine-save">Keep…</button>`),
      nine() === "saved" ? `<div class="status-line" role="status">Sent at 14:32. The mouse does not say whether it kept them: unplug it once and look.</div>` : ""]),
    [TURN]: () => fgrp("Keep in the mouse", [fr("Keep these changes", "This mouse can forget your changes when it is switched off. It stores them when it changes to another profile.", nine() === "saved" ? "" : `<button class="btn small" data-act="nine-turn">Keep…</button>`),
      nine() === "saved" ? `<div class="status-line" role="status">Done at 14:32. The mouse uses the same profile again, and its settings are as before. It does not say whether it keeps them: switch it off once and look.</div>` : ""]),
    [OFF]: () => fgrp("Keys", [link("What its keys do", "Kept in the keyboard, also on another computer. 1 changed", "sub:nine-office")])
      + fgrp("Other computers", [fr("Computer 1", "This one", `<span class="row-value">In use</span>`), fr("Computer 2", "Another one was connected here", `<button class="btn small" data-act="nine-host">Switch…</button>`), fr("Computer 3", "Nothing was connected here", "")]),
    [GLIGHT]: () => fgrp("Lighting", [chips("Effect", "While this is on, Device Center has the lights and the effect that the keyboard stores waits.", ["Its own", "Off", "One colour", "Breathing"], "Its own")], "Its own gives the lights back to the keyboard. They go back by themselves when Device Center closes.")
  };
  const board = (sel, cell) => `<div class="in-board" role="group" aria-label="The keyboard">${["1234567890", "QWERTYUIOP", "ASDFGHJKL;", "ZXCVBNM,./"].map(r => `<div>${[...r].map(k => `<button class="in-key" style="flex:1 1 0;${cell(k)}" aria-pressed="${k === sel}" aria-label="${k}"><span>${k}</span></button>`).join("")}</div>`).join("")}</div>`;
  const subs = {
    "nine-colours": () => `<div class="group-title">Colour of each key</div><div class="group"><div class="in-draw">${board("W", k => `box-shadow: inset 0 -5px 0 #${"WASD".includes(k) ? "ff3b30" : "2f6bff"}`)}</div><div class="in-legend"><i></i>4 changed<span>Choose a key in the drawing.</span></div></div>
      ${fgrp("W", [fr("Has now: red", "The original is blue.", `<button class="btn small in-back">Put the original back</button>`), `<div class="in-colours" role="group" aria-label="Colour">${Object.entries(PALETTE).map(([h, n]) => `<button class="in-sw" style="--sw:#${h}" aria-label="${n}" title="${n}" aria-pressed="${n === "Red"}"></button>`).join("")}<button class="btn small">Other colour…</button></div>`])}
      <div class="group"><div class="in-foot"><span>Not sent yet: 4 keys. The keyboard gets all of them at once, and each time counts for its memory.</span><button class="btn small">Cancel</button><button class="btn small primary">Save</button></div></div>
      <p class="footnote">Seen while the effect is "Colour of each key". The keyboard keeps this itself, also on another computer.</p>`,
    "nine-knob": () => `<div class="group-title">What each knob does</div><div class="group"><div class="in-cats"><span class="seg g wrap" role="group" aria-label="Layer">${[1, 2, 3, 4].map(n => `<button class="${n === 1 ? "on" : ""}" aria-pressed="${n === 1}">Layer ${n}</button>`).join("")}</span></div>
      <div class="in-list" role="group" aria-label="The knobs">${[["Knob 1, turned left", "Volume down"], ["Knob 1, turned right", "Volume up"], ["Knob 2, turned left", "Page Up"], ["Knob 2, turned right", "Page Down"]].map(([n, w], i) => `<button aria-pressed="${!i}"><i>${i + 1}</i><span>${n}<small>${w}</small></span></button>`).join("")}</div></div>
      ${fgrp("Knob 1, turned left", [fr("Does now: Volume down", "Not changed here.", `<button class="btn small in-back" disabled>Put the original back</button>`), `<div class="f-pick"><span class="chips">${["Mute", "Volume down", "Volume up", "Play or pause", "Previous track", "Next track"].map(v => `<button class="chip" aria-pressed="${v === "Volume down"}">${v}</button>`).join("")}</span></div>`])}
      <p class="footnote">The keyboard keeps this itself, also on another computer.</p>`,
    "nine-office": () => `<div class="group-title">What its keys do</div><div class="group"><div class="in-list" role="group" aria-label="The keys">${[["Calculator", "Opens the calculator"], ["Screen capture", "F13 · changed"], ["Lock", "Locks the computer"]].map(([n, w], i) => `<button aria-pressed="${i === 1}"><i>${i + 1}</i><span>${n}<small class="${i === 1 ? "changed" : ""}">${w}</small></span></button>`).join("")}</div></div>
      ${fgrp("Screen capture", [fr("Does now: F13", "The original is its own function.", `<button class="btn small in-back">Put the original back</button>`), `<div class="f-pick"><span class="chips">${["Escape", "Delete", "Insert", "Home", "End", "F13", "F14"].map(v => `<button class="chip" aria-pressed="${v === "F13"}">${v}</button>`).join("")}</span></div>`])}
      <p class="footnote">The keyboard keeps this itself, also on another computer. Only keys that the keyboard says can be changed are listed.</p>`
  };
  const TITLES = { "nine-colours": "Colours", "nine-knob": "Knobs", "nine-office": "Keys" };
  const facts = l => `<div class="facts">${l.map(([a, b]) => `<div><span>${a}</span><b>${b}</b></div>`).join("")}</div>`;
  const ask2 = (t, p, f, b) => `<div class="scrim"><div class="dialog" role="dialog" aria-label="${t}"><div class="dialog-icon">${I.warn}</div><h2>${t}</h2><p>${p}</p>${facts(f)}<div class="dialog-actions"><button class="btn" data-close="1">Cancel</button><button class="btn primary" data-close="1" ${b[1] ? `data-fx="${b[1]}"` : ""}>${b[0]}</button></div></div></div>`;
  const dialog = () => S.dialog.kind === "nine-host" ? ask2("Switch to computer 2?", "The keyboard leaves this computer at once, and you can't type here with it. To bring it back, press the key for computer 1 on the keyboard.", [["Device", "Logitech MX Keys S"], ["Part", "The whole keyboard"], ["Effect", "Connects to computer 2"], ["Way back", "The key 1 on the keyboard, or Device Center on the other computer"]], ["Switch", ""])
    : S.dialog.kind === "nine-turn" ? ask2("Keep what the mouse has now?", "The mouse changes to another profile for a moment and then back. The DPI can jump meanwhile. Nothing is written into the other profile.", [["Device", "VXE R1 PRO"], ["Part", "All of the profile in use"], ["Effect", "Another profile, then this one"], ["Way back", "Change a value again, then keep it again"]], ["Keep", "nine::saved"])
    : ask2("Keep what the mouse has now?", "The mouse writes everything it has now into its memory: your changes, and also what another program set since it was plugged in.", [["Device", "SteelSeries Rival 3 Gen 2"], ["Part", "DPI, polling rate, lights and buttons"], ["Effect", "Kept when it is unplugged"], ["Way back", "Change a value again, then keep it again"]], ["Keep", "nine::saved"]);

  /* ---------- Hooks ---------- */
  const mine = () => !!at() || send() !== undefined || !!nine();
  const page = (d, was) => {
    if (!mine()) return was;
    const cut = was.lastIndexOf('<p class="footnote">'), put = h => cut < 0 ? was + h : was.slice(0, cut) + h + was.slice(cut);
    if (d.id === MOUSE) return was.replace(/<div class="banner[\s\S]*$/, "").replace(/<div class="group-title">[\s\S]*$/, "") + sendPage();
    if (d.id === VIAL) return was.slice(0, was.indexOf('<div class="group-title">')) + fgrp("Keys", [row({ icon: I.hand, color: d.tone, title: "What each key does", sub: "1 changed", link: true })]) + extra[VIAL]() + `<p class="footnote">Every setting shows what the keyboard last confirmed.</p>`;
    if (d.id === KEYS) { const k = at(), top = was.indexOf('<div class="group-title">'), w = crash() ? was.slice(0, top) + crash() + was.slice(top) : was, c = w.lastIndexOf('<p class="footnote">');
      return w.slice(0, c) + fgrp(k === "open" ? "Opened by you" : "Not certain on this model", k === "open" ? [openRow] : k === "rowends" ? endRows : [k === "close" ? closed : "", tryRow]) + w.slice(c); }
    if (d.id === SIDE) return put(fgrp("Colours", [link("Colour of each key", "4 changed", "sub:nine-colours")]));
    return extra[d.id] ? put(extra[d.id]()) : was;
  };
  const open = () => S.sub === "try" && !!at() || !!subs[S.sub];
  const sub = d => subs[S.sub] ? subs[S.sub]() : d && d.id === NOVA ? (npages[at()] || npages.start)() : d && (d.id === BUDS || d.id === LOUD) ? (bpages[at()] || bpages.start)() : (pages[at()] || pages.start)();
  const bar = d => `<button class="back" data-go="home">${I.back}Home</button><button class="back in-up" data-go="dev:${d.id}" title="${d.name}">${I.back}<span>${d.name}</span></button><span class="main-title">${TITLES[S.sub] || "Try it"}</span>`;
  document.addEventListener("click", e => { if (e.target.closest && e.target.closest("[data-sub=try]")) S.sub = "try"; }, true);
  const sc = (dev, f, o) => ({ view: "device", dev, ...o, f: { bat: "bat-inputs", "in.dev": dev, ...f } });
  const b = (k, sub) => ({ view: "device", dev: BUDS, ...(sub ? { sub: "try" } : {}), f: { try: k } });
  const h = (k, sub) => ({ ...b(k, sub), dev: NOVA });
  const t = k => sc(KEYS, { try: k }, { sub: "try" }), n = (dev, f, o) => sc(dev, { nine: "1", ...f }, o);
  const scenes = {
    "Try it": {
      "try-row": ["The row on the page of the keyboard", sc(KEYS, { try: "row", [KEYS + ".light.keys"]: "breathing/none/2" })], "try-start": ["Before it starts", t("start")], "try-none": ["No old value: nothing is tried", t("none")], "try-sending": ["Sending and asking", t("sending")],
      "try-ask": ["Did it work?", t("ask")], "try-let": ["Letting go of a key: before it starts", t("letstart")], "try-let-ask": ["Letting go of a key: did it work?", t("letask")], "try-let-yes": ["Letting go of a key: yes", t("letyes")], "try-let-stuck": ["Letting go of a key: the old value is not back", t("letstuck")], "try-ends-row": ["Two rows: letting go, and the dead zone at the top", sc(KEYS, { try: "rowends", [KEYS + ".light.keys"]: "breathing/none/2" })], "try-top": ["Dead zone at the top: before it starts", t("topstart")], "try-top-ask": ["Dead zone at the top: did it work?", t("topask")], "try-top-yes": ["Dead zone at the top: yes", t("topyes")], "try-back": ["Putting it back", t("back")], "try-no": ["No: the old value is back", t("no")], "try-late": ["No answer in 30 seconds", t("late")], "try-other": ["The other number", t("other")],
      "try-nottaken": ["The keyboard did not take it", t("nottaken")], "try-stuck": ["The old value is not back yet", t("stuck")], "try-yes": ["Yes: open on this keyboard", t("yes")], "try-saved": ["The report is saved", t("saved")],
      "try-open": ["The setting is open", sc(KEYS, { try: "open", [KEYS + ".light.keys"]: "static/2f6bff/2" })], "try-closed": ["Closed again", sc(KEYS, { try: "close" })],
      "try-crash": ["After a crash: Home", sc(KEYS, { try: "crash" }, { view: "home" })], "try-crash-page": ["After a crash: the page of the keyboard", sc(KEYS, { try: "crash" })],
      "try-crash-back": ["After a crash: putting it back", sc(KEYS, { try: "crashback" }, { view: "home" })], "try-crash-stuck": ["After a crash: not connected", sc(KEYS, { try: "crashstuck", "in.state": "unplugged" }, { view: "home" })] },
    "Try it on earbuds and headphones": {
      "try-buds": ["The row on their page", b("row")], "try-buds-start": ["Before it starts", b("start", 1)], "try-buds-loud": ["Noise cancelling is on: nothing is tried", { ...b("loud", 1), dev: LOUD }], "try-buds-ask": ["Did it work?", b("ask", 1)],
      "try-buds-no": ["No: the old value is back", b("no", 1)], "try-buds-yes": ["Yes: open on these earbuds", b("yes", 1)], "try-buds-open": ["The setting is open", b("open")] },
    "Try it on gaming headsets": {
      "try-headset": ["The row on its page", h("row")], "try-headset-start": ["Before it starts", h("start", 1)], "try-headset-low": ["Nothing can go down: nothing is tried", h("low", 1)], "try-headset-ask": ["Did it work?", h("ask", 1)],
      "try-headset-no": ["No: the old value is back", h("no", 1)], "try-headset-yes": ["Yes: open on this headset", h("yes", 1)], "try-headset-open": ["The setting is open", h("open")] },
    "Send: a device that never answers": {
      "send-none": ["Nothing chosen", sc(MOUSE, { send: "" })], "send-chosen": ["A value chosen", sc(MOUSE, { send: "chosen" })], "send-wait": ["Sending", sc(MOUSE, { send: "wait" })], "send-sent": ["Sent, and not checked", sc(MOUSE, { send: "sent" })], "send-failed": ["Could not be sent", sc(MOUSE, { send: "failed" })] },
    "Send: ten bands": Object.fromEntries([["", "Nothing sent"], ["chosen", "Bands moved, not sent"], ["wait", "Sending"], ["sent", "Sent, and not checked"], ["failed", "Could not be sent"]].map(([k, n]) =>
      ["send-bands" + (k && "-" + k), [n, { view: "device", dev: FOUR4, f: { send: "", bands: k } }]])),
    "Nine settings": {
      "nine-vial": ["Knobs, layout, tapping and holding", n(VIAL)], "nine-knob": ["What each knob does", n(VIAL, {}, { sub: "nine-knob" })],
      "nine-side": ["The light at the sides", n(SIDE, { "in.zone": "sides" })], "nine-colours": ["Colour of each key", n(SIDE, {}, { sub: "nine-colours" })],
      "nine-save": ["Keep in the mouse", n(SAVE)], "nine-save-ask": ["Keep: before it is sent", n(SAVE, {}, { dialog: "nine-save" })], "nine-saved": ["Keep: sent", n(SAVE, { nine: "saved" })],
      "atk-keep": ["Keep, by another profile and back", n(TURN)], "atk-keep-ask": ["The same: before it is done", n(TURN, {}, { dialog: "nine-turn" })], "atk-keep-done": ["The same: done", n(TURN, { nine: "saved" })],
      "nine-office": ["Keys kept in the keyboard, other computers", n(OFF)], "nine-office-keys": ["What its keys do", n(OFF, {}, { sub: "nine-office" })], "nine-host": ["Before it leaves this computer", n(OFF, {}, { dialog: "nine-host" })],
      "nine-lights": ["Lights of a newer G keyboard", n(GLIGHT)] }
  };
  return { devices, ids: Object.keys(devices), on: mine, page, headset: (d, was) => d.id === HEAD ? headPage(was) : d.id === FOUR4 ? fourPage(was) : BESIDE[d.id] ? besidePage(d, was) : d.id === BUDS ? budsPage(was) : d.id === NOVA ? novaPage(was) : was, open, sub, bar, dialog, asks: k => /^nine-/.test(k), home: () => crash(), scenes };
})();
