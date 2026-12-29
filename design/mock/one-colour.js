/* One colour on all devices: a page reached from Home that sends one colour, or Off, to every connected mouse and keyboard whose lights can
   be set already. Loaded before the main script of index.html, which calls it only while a state of this file is open, so every approved
   state is as before. Approved 2026-12-25 by the coordinator, under the owner's delegation. Notes: NOTES.md, "One colour on all devices". Values are made up. */
const ONE = (() => {
  const at = () => FX() && S.f && S.f.one;
  const COLOURS = [["ff3b30", "Red"], ["ff9500", "Orange"], ["ffd60a", "Yellow"], ["34d058", "Green"], ["32d5e6", "Cyan"], ["2f6bff", "Blue"], ["a855f7", "Purple"], ["ff4fa3", "Pink"], ["ffffff", "White"]];
  const go = (k, label, cls = "small", off) => `<button class="btn ${cls}" ${off ? "disabled" : ""} data-fx="one::${k}:">${label}</button>`;
  const dot = c => c === "off" ? `<i class="one-dot none" role="img" aria-label="Off"></i>` : c ? `<i class="one-dot" style="--sw:#${c}" role="img" aria-label="Colour"></i>` : "";
  const tick = (on, name, off) => `<button class="switch ${on ? "on" : ""}" role="switch" aria-checked="${on}" aria-label="${name}" ${off ? "disabled" : ""} data-toggle="one"></button>`;
  const mark = { ok: `<span class="one-mark ok">Confirmed</span>`, wait: `<span class="one-mark">Waiting</span>`, sent: `<span class="spin-s"></span>`, bad: `<span class="one-mark bad">Unplugged</span>`, ref: `<span class="one-mark bad">Refused</span>`, mute: `<span class="one-mark bad">No answer</span>`, left: `<span class="one-mark">Left out</span>`, said: `<span class="one-mark">Sent</span>`, none: `<span class="one-mark warn">Not confirmed</span>` };
  const row = (title, sub, right) => `<div class="row noicon"><span class="row-main"><span class="row-title">${title}</span><span class="row-sub">${sub}</span></span><span class="row-actions">${right || ""}</span></div>`;
  const grp = (title, rows, note) => rows.length ? `<div class="group-title">${title}</div><div class="group">${rows.join("")}</div>${note ? `<p class="footnote">${note}</p>` : ""}` : "";
  const banner = (cls, bold, rest) => `<div class="banner ${cls}" role="status">${cls === "info" ? I.info : I.warn}<span class="grow"><b>${bold}</b> ${rest}</span></div>`;

  /* What each device will do. "c": blue is chosen, "o": Off is chosen. */
  const DEV = [
    { n: "Basilisk V3 Pro", c: ["Gets this colour: logo, wheel and strip", "2f6bff"], o: ["Goes off: logo, wheel and strip", "off"] },
    { n: "G502 HERO", c: ["Gets this colour: logo and DPI lights. Stored in the device: 2 of its 100 changes a day", "2f6bff"], o: ["Goes off: logo and DPI lights. Stored in the device: 2 of its 100 changes a day", "off"] },
    { n: "Keychron Q1 HE", c: ["Gets the nearest colour it can show: keys", "2e6aff"], o: ["Goes off: keys", "off"] },
    { n: "Attack Shark X85 PRO", c: ["Gets this colour: keys. Its brightness goes from 0% to 100%, or it would stay dark", "2f6bff"], o: ["Is dark already. Nothing is sent", "off"] },
    { n: "Apex 3 TKL", c: ["Has only brightness, no colour from here. Stays lit as it is", ""], o: ["Goes dark: brightness 0%", "off"] }
  ];
  const WAVE = { n: "Naga V2 Pro", t: "Shows a wave now, which Device Center cannot set. It could not be put back, so it is left out unless you turn it on" };
  const M1 = k => k === "off" ? ["Goes dark: brightness 0%", "off"] : null;
  const OUT = [["MonsGeek M1 V5 TMR", 'Which value means one colour is not certain on this model. Off works. "Check my device" on its page says how you can help to find out'], ["Akko 5075B Plus", "Connect the keyboard by its cable to change this"], ["Basilisk V3", "It uses its stored profile 3. This can only be changed in profile 1: choose that first"], ["DeathAdder V2 Pro", "Asleep, off or out of reach. Move it, then look again"], ["Viper V3 Pro", "Has no light that Device Center can set"]];

  const picker = (sel, own, lock) => `<div class="group-title">Colour</div><div class="group"><div class="row noicon side"><span class="row-main"><span class="row-title">${sel === "off" ? "Off" : sel ? (COLOURS.find(c => c[0] === sel) || [0, "#" + sel])[1] : "Choose a colour, or Off"}</span></span></div>
    <div class="in-colours" role="group" aria-label="Colour">${COLOURS.map(([h, n]) => `<button class="in-sw" style="--sw:#${h}" aria-label="${n}" title="${n}" aria-pressed="${h === sel}" ${lock ? "disabled" : ""} data-fx="one::ready:"></button>`).join("")}
      <button class="chip" aria-pressed="${sel === "off"}" ${lock ? "disabled" : ""} data-fx="one::off:">Off</button><button class="btn small" aria-expanded="${!!own}" ${lock ? "disabled" : ""} data-fx="one::${own ? "ready" : "own"}:">Other colour…</button></div>
    ${own ? `<div class="in-own"><span class="in-own-sw" style="background:#1fb6a8" role="img" aria-label="The colour you are choosing"></span><div>${[["Red", 31], ["Green", 182], ["Blue", 168]].map(([n, v]) => `<label class="in-rgb"><span>${n}</span><input type="range" min="0" max="255" value="${v}" aria-label="${n}"><b>${v}</b></label>`).join("")}</div><div class="in-own-end"><span class="in-num" role="textbox" tabindex="0" aria-label="Colour as a code">#1fb6a8</span>${go("ready", "Use it", "small primary")}</div></div>` : ""}</div>`;
  const HEAD = `<div class="home-head chk-head"><h1>One colour on all devices</h1></div>`;
  const LEAD = `<p class="chk-lead">Sends one colour, or Off, to every connected mouse and keyboard whose lights Device Center can set. Nothing is sent until you press the button, and nothing by itself when a device connects.</p>`;
  const NOTE = "A device counts only when it says that it has the colour. Colours look different from device to device.";

  const plan = (k, sel, o = {}) => {
    const will = DEV.map(d => { const [t, c] = d[k]; return row(d.n, t, d.n === "Apex 3 TKL" && k === "c" || d.n === "Attack Shark X85 PRO" && k === "o" ? dot(c) : dot(c) + tick(true, d.n)); });
    if (k === "o") will.push(row("MonsGeek M1 V5 TMR", M1("off")[0], dot("off") + tick(true, "MonsGeek M1 V5 TMR")));
    will.push(row(WAVE.n, WAVE.t, tick(!!o.wave, WAVE.n)));
    const n = 4 + (k === "o" ? 1 : 0) + (o.wave ? 1 : 0);
    return `${HEAD}${LEAD}${picker(sel, o.own)}${grp("What will happen", will, NOTE)}
      <div class="chk-actions">${go("run", k === "o" ? `Turn off ${n} devices` : `Set on ${n} devices`, "primary")}${go("reading", "Look again", "")}</div>
      ${grp("Left out", OUT.filter(x => k === "c" || !x[0].startsWith("MonsGeek")).map(([n, t]) => row(n, t)))}`;
  };
  /* While it goes and after it: the same rows, each with how it stands. */
  const states = {
    run: [["Basilisk V3 Pro", "Logo, wheel and strip", "ok"], ["G502 HERO", "Waiting for it to confirm", "sent"], ["Keychron Q1 HE", "Its turn comes later", "wait"], ["Attack Shark X85 PRO", "Its turn comes later", "wait"]],
    done: [["Basilisk V3 Pro", "Logo, wheel and strip", "ok"], ["G502 HERO", "Logo and DPI lights", "ok"], ["Keychron Q1 HE", "Keys", "ok"], ["Attack Shark X85 PRO", "Keys, and brightness", "ok"]],
    part: [["Basilisk V3 Pro", "Logo, wheel and strip", "ok"], ["G502 HERO", "Is not plugged in. Has it: logo. Not: DPI lights", "bad"], ["Keychron Q1 HE", "Sent, and it did not say that it has it", "none"], ["Attack Shark X85 PRO", "It gave no answer and may be asleep or out of reach", "mute"], ["Cobra Pro", "This device cannot be asked for this change", "ref"]],
    backrun: [["Basilisk V3 Pro", "All colours, as before", "ok"], ["G502 HERO", "Waiting for it to confirm", "sent"], ["Keychron Q1 HE", "Its turn comes later", "wait"], ["Attack Shark X85 PRO", "Its turn comes later", "wait"]],
    back: [["Basilisk V3 Pro", "All colours, as before", "ok"], ["G502 HERO", "Breathing, #FF3B30, as before", "ok"], ["Keychron Q1 HE", "One colour, #FFFFFF, as before", "ok"], ["Attack Shark X85 PRO", "Wave, brightness 0%, as before", "ok"]],
    backleft: [["Basilisk V3 Pro", "All colours, as before", "ok"], ["G502 HERO", "Was changed elsewhere since: One colour, #34D058. Nothing was sent. Put back asks about it first", "left"], ["Keychron Q1 HE", "One colour, #FFFFFF, as before", "ok"], ["Attack Shark X85 PRO", "Brightness 50%: the nearest to brightness 40%, which it had", "ok"], ["Naga V2 Pro", "Does not come back, because it could not be kept: a wave", "left"]],
    backpart: [["Basilisk V3 Pro", "All colours, as before", "ok"], ["G502 HERO", "Is not plugged in", "bad"], ["Keychron Q1 HE", "One colour, #FFFFFF, as before", "ok"], ["Attack Shark X85 PRO", "Sent, and it did not say that it has it. Came back: keys. Not: brightness", "none"]]
  };
  const ASK = [["Basilisk V3 Pro", "Was changed elsewhere since: Breathing, #34D058. Put back goes to what it had before that"], ["G502 HERO", "Breathing, #FF3B30, as before"], ["Keychron Q1 HE", "One colour, #FFFFFF, as before"], ["Attack Shark X85 PRO", "Wave, brightness 0%, as before"]];
  const KEPT = [["Basilisk V3 Pro", "All colours"], ["G502 HERO", "Breathing, #FF3B30"], ["Keychron Q1 HE", "One colour, #FFFFFF"], ["Naga V2 Pro", "Does not come back, because it could not be kept: a wave"]];
  const list = k => grp(k.startsWith("back") ? "Put back" : "Devices", states[k].map(([n, t, m]) => row(n, t, mark[m])), k.startsWith("back") ? "" : NOTE);
  const BACK = "Put back goes to what each device had before the first colour, read at 14:31.";
  const STOPS = "A device that has its colour already keeps it. You can put it back.";
  const LATER = "G502 HERO is not plugged in. It can be tried again when it is back.";
  const after = (k, said, acts, note) => `${HEAD}${said}${picker(k.startsWith("back") ? "" : "2f6bff", false, k === "run" || k === "backrun")}${list(k)}<div class="chk-actions">${acts}</div>${note ? `<div class="chk-note">${note}</div>` : ""}`;
  /* A keyboard that never says which colours it has: it gets the colour, counts as sent and not as confirmed, and goes back to its own lights. */
  const APEX = "Apex Pro Gen 3", TELLS = `${APEX} can't say which colours it has, so it is only sent to it.`;
  /* A model on which nobody is known to have seen the way back says so. Unplugged at "Put back", it has its own lights already. */
  const NOBODY = " As far as we know, nobody has tried to put its own lights back on this model yet. Unplugging it does that too";
  const mute = k => { const few = DEV.slice(0, 3), sub = { ready: "Gets this colour: all keys, until it is unplugged. It can't say whether it has it", off: "Goes dark: all keys, until it is unplugged. It can't say whether it is dark", new: `Gets this colour: all keys, until it is unplugged. It can't say whether it has it.${NOBODY}` }[k];
    const said = (rows, last) => grp(k === "back" ? "Put back" : "Devices", [...rows.map(([n, t, m]) => row(n, t, mark[m])), row(APEX, last, mark.said)], k === "back" ? "" : NOTE);
    if (sub) return `${HEAD}${LEAD}${picker(k === "off" ? "off" : "2f6bff")}${grp("What will happen", [...few.map(d => { const [t, c] = d[k === "off" ? "o" : "c"]; return row(d.n, t, dot(c) + tick(true, d.n)); }), row(k === "new" ? "Apex Pro TKL" : APEX, sub, dot(k === "off" ? "off" : "2f6bff") + tick(true, k === "new" ? "Apex Pro TKL" : APEX))], NOTE)}
      <div class="chk-actions">${go("mutedone", k === "off" ? "Turn off 4 devices" : "Set on 4 devices", "primary")}${go("reading", "Look again", "")}</div>`;
    if (k === "gone") return `${HEAD}${banner("warn", "Put back: 3 of 4 devices confirmed it.", "Nothing is tried again by itself.")}${picker("")}${grp("Put back", [...states.back.slice(0, 3).map(([n, t, m]) => row(n, t, mark[m])), row(APEX, "Is not plugged in. Without power it goes back to its own lights by itself", mark.left)])}`;
    return k === "done" ? `${HEAD}${banner("info", "Blue: 3 of 4 devices confirmed it.", TELLS)}${picker("2f6bff")}${said(states.done.slice(0, 3), "Sent at 14:32. It does not say whether it took it")}<div class="chk-actions">${go("muteback", "Put back", "primary")}${go("saved", "Keep as a scene…", "")}</div><div class="chk-note">Put back goes to what each device had before the first colour, read at 14:31. ${APEX} goes back to its own lights.</div>`
      : `${HEAD}${banner("info", "Put back: 3 of 4 devices confirmed it.", `${APEX} was told to show its own lights again. It can't say whether it does.`)}${picker("")}${said(states.back.slice(0, 3), "Its own lights again. Sent at 14:35")}<div class="chk-note">If it does not show its own lights, unplug it and plug it in again.</div>`; };
  const page = () => {
    const k = at();
    if (/^mute/.test(k)) return mute(k.slice(4));
    switch (k) {
      case "reading": return `${HEAD}${LEAD}${picker("")}<div class="group-title">Devices</div><div class="group"><div class="status-line" role="status"><span class="spin-s"></span><span>Reading the lights of 11 devices: 3 read…</span></div></div>`;
      case "choose": return `${HEAD}${LEAD}${picker("")}${grp("Can be set", [...DEV.map(d => row(d.n, d.n === "Apex 3 TKL" ? "Only brightness" : "Colour and Off")), row("MonsGeek M1 V5 TMR", "Only Off"), row(WAVE.n, "Colour and Off")])}${grp("Left out", OUT.slice(1).map(([n, t]) => row(n, t)))}`;
      case "kept": return `${HEAD}${LEAD}${picker("")}${grp("Can be set", DEV.map(d => row(d.n, d.n === "Apex 3 TKL" ? "Only brightness" : "Colour and Off")))}<div class="chk-actions">${go("backrun", "Put back", "")}${go("reading", "Look again", "")}${go("forget", "Forget what was kept…", "")}</div><div class="chk-note">${BACK}</div>`;
      case "forget": return `${HEAD}${banner("warn", "Forget what the lights showed before?", "Their lights stay as they are now, and it can never be put back.")}${grp("Devices", KEPT.map(([n, t]) => row(n, t)))}<div class="chk-actions">${go("choose", "Forget", "red")}${go("kept", "Cancel", "")}</div><div class="chk-note">${BACK}</div>`;
      case "off": return plan("o", "off"); case "own": return plan("c", "2f6bff", { own: true }); case "wave": return plan("c", "2f6bff", { wave: true });
      case "none": return `${HEAD}${LEAD}${grp("Left out", OUT.slice(3).map(([n, t]) => row(n, t)))}<p class="chk-lead" style="margin-top:14px">No connected mouse or keyboard has lights that can be set here now.</p><div class="chk-actions">${go("reading", "Look again", "")}</div>`;
      case "run": return after(k, "", go("done", "Stop after this one", ""), STOPS);
      case "done": return after(k, banner("info", "Blue: 4 of 4 devices confirmed it.", "Apex 3 TKL stayed as it was."), go("backrun", "Put back", "primary") + go("saved", "Keep as a scene…", ""), BACK);
      case "same": return `${HEAD}${LEAD}${picker("2f6bff")}${grp("What will happen", DEV.slice(0, 3).map(d => row(d.n, "Has this colour already. Nothing is sent", dot(d.c[1]))), NOTE)}<div class="chk-actions">${go("run", "Nothing to send", "primary", true)}${go("reading", "Look again", "")}</div>`;
      case "runread": return after("run", "", go("done", "Stop after this one", ""), STOPS).replace("Waiting for it to confirm", "Reading what it has now");
      case "part": return after(k, banner("warn", "Blue: 1 of 5 devices confirmed it.", "Nothing is tried again by itself."), go("run", "Try again on 3 devices", "primary") + go("backrun", "Put back", ""), `${LATER} ${BACK}`);
      case "backask": return `${HEAD}${banner("warn", "A light was changed elsewhere since.", "Look below before you put it back.")}${grp("Put back", ASK.map(([n, t]) => row(n, t)))}<div class="chk-actions">${go("backrun", "Put back", "primary")}${go("done", "Cancel", "")}</div><div class="chk-note">${BACK}</div>`;
      case "backsame": return `${HEAD}${banner("warn", "One of these may be a device you changed before.", "Turn it on only if it is the same one.")}${grp("Put back", [row("Basilisk V3 Pro", "Is not plugged in"), row("Basilisk V3 Pro", "May be the same device that was changed at another port or by another connection. That one had: All colours. Turn it on only if it is the same one", tick(false, "Basilisk V3 Pro"))])}<div class="chk-actions">${go("backrun", "Put back", "primary")}${go("done", "Cancel", "")}</div><div class="chk-note">${BACK}</div>`;
      case "backrun": return after(k, "", "");
      case "back": return after(k, banner("info", "Put back: 4 of 4 devices confirmed it.", "They have what they had at 14:31."), "");
      case "backpart": return after(k, banner("warn", "Put back: 2 of 4 devices confirmed it.", "Nothing is tried again by itself."), go("backrun", "Try again on 1 device", "primary"), LATER);
      case "backleft": return after(k, banner("warn", "Put back: 3 of 5 devices confirmed it.", "Nothing is tried again by itself."), go("backask", "Put back", "primary"), BACK);
      default: return plan("c", "2f6bff");
    }
  };
  const V = f => ({ view: "onecolour", f: { one: f } });
  const all = {
    "one-home": ["Home: the row", { view: "home", f: { one: "home" } }],
    "one-reading": ["Reading what the devices have", V("reading")], "one-choose": ["No colour chosen yet", V("choose")], "one-kept": ["Opened later, with something to put back", V("kept")], "one-forget": ["Forget what was kept?", V("forget")], "one-ready": ["Blue: what will happen", V("ready")], "one-own": ["Another colour", V("own")], "one-off": ["Off: what will happen", V("off")],
    "one-wave": ["One that cannot be put back, turned on", V("wave")], "one-none": ["Nothing can be set", V("none")], "one-run": ["Sending", V("run")], "one-run-read": ["Sending: the next one is read", V("runread")], "one-done": ["All confirmed", V("done")], "one-same": ["All had it already", V("same")],
    "one-part": ["Unplugged, not confirmed, refused", V("part")], "one-back-ask": ["Put back: one was changed elsewhere", V("backask")], "one-back-same": ["Put back: the same mouse by its cable?", V("backsame")], "one-back-run": ["Putting back", V("backrun")], "one-back": ["All put back", V("back")], "one-back-part": ["Not all put back", V("backpart")], "one-back-left": ["Two of them left out", V("backleft")],
    "one-mute": ["A keyboard that never says its colours", V("muteready")], "one-mute-off": ["The same, Off", V("muteoff")], "one-mute-done": ["The same: sent, not confirmed", V("mutedone")], "one-mute-back": ["The same: back to its own lights", V("muteback")], "one-mute-new": ["The same, on a model whose way back nobody has tried", V("mutenew")], "one-mute-gone": ["The same, unplugged before Put back", V("mutegone")]
  };
  return {
    open: () => S.view === "onecolour", page,
    home: () => at() === "home" ? `<div class="group" style="margin-top:14px"><div class="row noicon link" role="button" tabindex="0" data-fx="one::reading:" data-one="1"><span class="row-main"><span class="row-title">One colour on all devices</span><span class="row-sub">Sets the lights of your mice and keyboards together, or turns them off</span></span>${I.chev}</div></div>` : "",
    scenes: { "One colour on all devices": all }
  };
})();
