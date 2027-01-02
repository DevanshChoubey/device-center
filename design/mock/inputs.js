/* Mice and keyboards (approved 2026-12-23 by the owner). Loaded before the main script of index.html, which calls it only while a
   scene of this file is open, so every approved scene is as before. Values are made up. The settings, their values and their limits are those
   of crates/dc-core/src/input.rs: a control is drawn only for an Offer, and one that is only read says why. What each key or button does
   is crates/dc-core/src/input_keys.rs: names and reasons are a KeyOffer's. How deep a key must go is set for one key, or for several at once (magnetic.js).
   S.f, by "<device>.<key>": "a" confirmed, "a>b" b waits, "a!b" b was not confirmed (as in the page kit). "in.*" is what the page itself
   keeps (the zone, the key that is chosen), which no device is asked about. "in.state": "reading" | "asleep" | "unplugged" | "noaccess" |
   "noanswer" | "failed", for the device of the scene. */
const INP = (() => {
  const EF = { off: "Off", static: "One colour", breathing: "Breathing", spectrum: "All colours", wave: "Wave", reactive: "When pressed", two: "Breathing, two colours", random: "Breathing, all colours", back: "Wave, other way", stars: "Stars", ring: "Ring when pressed", other: "Another effect" };
  const ZONE = { whole: "Whole device", logo: "Logo", dpi: "DPI lights", wheel: "Wheel", strip: "Strip", keys: "Keys", sides: "Sides", below: "Below the keys" };
  const USES = { off: [], static: ["colour"], breathing: ["colour", "speed"], spectrum: ["speed"], wave: ["speed"], reactive: ["colour", "speed"], two: ["colour", "second"], random: [], back: ["speed"], stars: ["speed"], ring: ["colour"], other: [] };
  const SWATCH = [["ff3b30", "Red"], ["ff9500", "Orange"], ["ffd60a", "Yellow"], ["34d058", "Green"], ["32d5e6", "Cyan"], ["2f6bff", "Blue"], ["a855f7", "Purple"], ["ff4fa3", "Pink"], ["ffffff", "White"]];
  const minutes = s => +s === 0 ? "Never" : +s < 60 ? `${s} seconds` : +s === 60 ? "1 minute" : `${s / 60} minutes`;
  const DEVICES = {
    inmouse: { name: "Razer Basilisk V3 Pro", kind: "mouse", by: "receiver", tone: "#4caf50", pct: 56,
      dpi: { min: 100, max: 30000, step: 50, stages: 5 }, zones: { logo: ["static", "34d058", 0], wheel: ["spectrum", "", 2], strip: ["reactive", "2f6bff", 2] },
      effects: ["off", "static", "breathing", "spectrum", "reactive"], speeds: 4,
      profiles: [1, 2, 3],
      vals: { profile: "1", dpi: "1600", stages: "400,800,1600,3200@2", poll: "1000", sleep: "300", wheel: "steps", reel: "on", accel: "off", "bri.logo": "80", "bri.wheel": "60", "bri.strip": "80", map: "tiltl=Volume down~tiltr=Volume up" } },
    inkeys: { name: "MonsGeek M1 V5 HE", kind: "keyboard", by: "cable", tone: "#3a9fd0", noBattery: "The battery can't be read by cable.",
      zones: { keys: ["breathing", "ff9500", 2] }, effects: ["off", "static", "breathing", "spectrum", "wave", "reactive"], speeds: 4,
      vals: { profile: "0", "sleep.lr": "120", "sleep.lb": "120", "sleep.dr": "1680", "sleep.db": "1680", swap: "off", debounce: "5", poll: "1000", "bri.keys": "75", map: "-", depth: "w=0.4,a=0.4,s=0.4,d=0.4" } },
    /* The keyboard whose keys can be changed. */
    inkeys60: { name: "MonsGeek FUN60 Ultra", kind: "keyboard", by: "cable", tone: "#3a9fd0", noBattery: "The battery can't be read by cable.", small: true, deep: true,
      zones: { keys: ["breathing", "ff9500", 2] }, effects: ["off", "static", "breathing", "spectrum", "wave", "reactive"], speeds: 4,
      vals: { profile: "0", "sleep.lr": "120", "sleep.lb": "120", "sleep.dr": "1680", "sleep.db": "1680", swap: "off", debounce: "5", poll: "1000", "bri.keys": "75", map: "caps=Left Ctrl~rctrl=Mute", depth: "w=0.4,a=0.4,s=0.4,d=0.4", rapid: "w,a,s,d" } },
    inkeysbatt: { name: "Razer BlackWidow V4 Tenkeyless HyperSpeed", kind: "keyboard", by: "receiver", tone: "#8f6be8", pct: 72,
      zones: { keys: ["wave", "", 2] }, effects: ["off", "static", "breathing", "spectrum", "wave", "reactive"], speeds: 4, vals: { sleep: "600", "bri.keys": "60" } },
    /* A VIA keyboard: its places are rows and columns, and it has several layers. */
    invia: { name: "Hobby Board", kind: "keyboard", by: "cable", tone: "#5b8def", noBattery: "The battery can't be read by cable.", layers: 4, zones: {}, effects: [], speeds: 0, vals: { map: "k1=F5" } },
    /* A Logitech mouse that keeps DPI, rate and buttons in one stored profile. It has no lights and no switchable wheel. */
    inlogi: { name: "Logitech G502 X LIGHTSPEED", kind: "mouse", by: "receiver", tone: "#5b8def", pct: 78, logi: true,
      dpi: { min: 100, max: 25600, step: 50, stages: 5 }, zones: {}, effects: [], speeds: 0, profiles: [1, 2],
      vals: { profile: "1", dpi: "2400", stages: "800,1200,1600,2400,3200@3", poll: "500", onboard: "on", map: "shift=Mute" } },
    /* All its settings are one block, and it has one profile. */
    inaula: { name: "AULA V9 Ultra", kind: "mouse", by: "cable", tone: "#3a9fd0", pct: 70, noNow: true, mm: { low: "1.0 mm", high: "2.0 mm" }, rates: ["125", "250", "500", "1000", "2000", "4000", "8000"], debounced: true,
      dpi: { min: 100, max: 42000, step: 50, stages: 3, fixed: true }, zones: {}, effects: [], speeds: 0,
      vals: { stages: "400,800,1600@2", lift: "low", straight: "off", sync: "off", debounce: "4", poll: "1000", sleep: "300", map: "-" } },
    inironclaw: { name: "Corsair Ironclaw RGB Wireless", kind: "mouse", by: "cable", tone: "#5b8def",
      zones: {}, vals: { active: "1", "bri.whole": "60", poll: "1000" } },
    ...OFFICE.devices,
    inapex: { name: "SteelSeries Apex Pro TKL (2023)", kind: "keyboard", by: "cable", tone: "#3a9fd0", keysOnly: true, zones: {}, effects: [], speeds: 0, vals: { map: "caps=Escape" } },
    inother: { name: "Logitech G502 X", kind: "mouse", by: "cable", tone: "#93a0b8", none: true },
    inotherbatt: { name: "Razer Orochi V2", kind: "mouse", by: "receiver", tone: "#93a0b8", none: true, pct: 62 },
    ...UNB.devices,
    ...LAY.devices,
    ...TRY.devices
  };
  Object.assign(DEVICES, POP.devices);   /* popular-mice.js */
  DEVICES.inwooting = { ...DEVICES.inkeys60, id: "inwooting", name: "Wooting 60HE+", vals: { map: "", depth: "" } };
  /* The lights of a Razer Huntsman V2: every effect it is known to have. */
  DEVICES.inhuntsv2 = { ...DEVICES.inkeys, id: "inhuntsv2", name: "Razer Huntsman V2", tone: "#4caf50", zones: { keys: ["two", "ff3b30", 1, "2f6bff"] }, speeds: 2, timed: ["wave", "back", "stars"],
    effects: ["off", "static", "breathing", "spectrum", "wave", "reactive", "two", "random", "back", "stars"], vals: { profile: "1", poll: "1000", "bri.keys": "75" } };
  DEVICES.inhunts60 = { ...DEVICES.inkeys60, id: "inhunts60", name: "Razer Huntsman V3 Pro Mini", tone: "#4caf50" };   /* magnetic.js: a change that stays */
  /* Reduced board for the profile/default and per-key depth states. */
  DEVICES.inq1he = { ...DEVICES.inkeys60, id: "inq1he", name: "Keychron Q1 HE 8K", vals: { ...DEVICES.inkeys60.vals, depth: "w=1.23", map: "-" } };
  DEVICES.inapexpro = { ...DEVICES.inkeys60, id: "inapexpro", name: "SteelSeries Apex Pro Gen 3", presses: true, top: 4.0 };   /* magnetic.js: a second press */
  Object.assign(DEVICES, ATK.devices);   /* atk-mice.js */
  const X = d => DEVICES[d.id];
  const KIND = { mouse: "Mouse", keyboard: "Keyboard" };
  const word = d => X(d).kind;
  const on = () => FX() && S.f && S.f.bat === "bat-inputs";
  const state = id => S.f["in.dev"] === id ? fv("in.state", "") : "";
  const val = (d, k) => fval(`${d.id}.${k}`, X(d).vals[k]);
  const ui = (k, v) => `in.${k}::${v}:`;
  const S16 = p => `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">${p}</svg>`;
  const ICO = {
    back: S16('<path d="M3 6.5h6.5a3.5 3.5 0 0 1 0 7H6"/><path d="M5.8 3.5 2.8 6.5l3 3"/>'),
    depth: S16('<path d="M3 3h10M8 5.5v6M5.5 9 8 11.5 10.5 9M3 14h10"/>')
  };
  const ART_IN = {
    mouse: '<svg viewBox="0 0 120 120" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><path d="M60 12c20 0 28 14 28 34v26c0 22-10 36-28 36S32 94 32 72V46c0-20 8-34 28-34z" fill="var(--card)"/><path d="M60 12v12M60 44v10M33 56c10-3 44-3 54 0"/><rect x="55" y="24" width="10" height="20" rx="5"/><path d="M28 58c-3 6-3 14 0 20"/></svg>',
    keyboard: '<svg viewBox="0 0 120 120" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round" stroke-linejoin="round"><rect x="8" y="34" width="104" height="54" rx="10" fill="var(--card)"/><path d="M20 47h6M34 47h6M48 47h6M62 47h6M76 47h6M90 47h10M20 60h10M38 60h6M52 60h6M66 60h6M80 60h20M20 74h8M38 74h40M88 74h12"/></svg>'
  };

  /* ---------- The device as index.html draws it ---------- */
  const view = d => {
    const x = X(d), st = state(d.id), gone = ["asleep", "unplugged", "noaccess", "noanswer", "failed"].includes(st);
    d.link = gone ? "off" : "live";
    if (d.parts[0]) {
      if (S.f["in.pct"] && S.f["in.dev"] === d.id) d.parts[0].pct = +S.f["in.pct"];
      if (["reading", "noaccess", "noanswer", "failed"].includes(st)) { d.parts[0].pct = null; d.parts[0].note = { reading: "not read yet", noaccess: "no access", noanswer: "no answer", failed: "not read" }[st]; }
    }
    if (st === "unplugged" && x.by === "cable") d.battLine = null;
    d.cardLine = x.none ? `${KIND[x.kind]} · can't be controlled yet` : x.noBattery && !gone ? `${KIND[x.kind]} · battery can't be read by cable` : KIND[x.kind];
    d.navSub = gone ? null : x.none ? "Can't be controlled yet" : x.noBattery || !d.parts[0] ? `${KIND[x.kind]} · by cable` : d.parts[0].pct == null ? "Reading…" : null;
  };
  const fresh = (d, short) => {
    const F = (c, t) => `<span class="fresh ${c}"><i></i>${t}</span>`, x = X(d);
    switch (state(d.id)) {
      case "reading": return F("", "Reading…");
      case "asleep": return F("off", short ? "Asleep" : "Asleep · last read 14:29");
      case "unplugged": if (x.by === "bluetooth") return F("off", short ? "Not connected" : "Not connected · last read 14:29"); return F("off", short ? "Unplugged" : "Unplugged · last read 14:29");
      case "noaccess": return F("off", "No access");
      case "noanswer": return F("off", "No answer");
      case "failed": return F("off", "Not readable");
    }
    if (x.none && x.pct == null) return F("", "Plugged in");
    return F("", short ? "On" : "On · read 14:32");
  };
  const banner = d => {
    const w = word(d), by = X(d).by, at = " Values below are from 14:29.", B = (k, t) => `<div class="banner ${k}" role="status">${k === "warn" ? I.warn : I.info}<span class="grow">${t}</span></div>`;
    switch (state(d.id)) {
      case "asleep": return B("info", `<b>The ${w} is asleep, off or out of reach.</b>${at} ${w === "mouse" ? "Move it or press one of its buttons" : "Press one of its keys"}; this page fills in when it answers.`);
      case "unplugged": if (by === "bluetooth") return B("info", `<b>The ${w} is not connected.</b>${at} It is asleep, off, out of reach or with another computer. This page fills in when it connects.`); return B("info", `<b>${by === "receiver" ? `The receiver of the ${w}` : `The ${w}`} is unplugged.</b>${at} Plug it in again.`);
      case "noanswer": return B("warn", `<b>The ${w} does not answer.</b> It is plugged in. It is asked again every minute.`);
      case "failed": return B("warn", `<b>Device Center could not read this ${w}.</b> The system reported: input/output error. It is tried again every minute.`);
      case "noaccess": if (d.id === "invia") return ACC.banner(); if (d.id === "inironclaw") return B("info", "<b>Device Center does not open this mouse on this computer yet.</b> No source shows whether what its buttons type comes together with its settings, and what is typed is never read. A report from “Check my device” shows what comes there, and can change that."); if (X(d).helper) return B("warn", (X(d).words || ATK).missing); return B("warn", `<b>Linux does not let Device Center open this ${w}.</b> Unplug ${by === "receiver" ? "its receiver" : "it"} and plug it in again. If that does not help, install the rule file that comes with Device Center, 60-device-center-input.rules. The Flatpak version cannot do this.`);
    }
    return "";
  };
  /* Changes are off: why, for the footnote. */
  const offNote = d => ({ asleep: `Changes are off until the ${word(d)} answers.`, unplugged: X(d).by === "bluetooth" ? `Changes are off until the ${word(d)} is connected.` : `Changes are off until the ${X(d).by === "receiver" ? "receiver" : word(d)} is plugged in.` })[state(d.id)];
  const isOld = d => ["asleep", "unplugged"].includes(state(d.id));
  const noValues = d => ["reading", "noaccess", "noanswer", "failed"].includes(state(d.id));
  const busy = d => Object.entries(S.f).some(([k, v]) => k.startsWith(d.id + ".") && String(v).includes(">"));
  const ctx = d => ({ live: !isOld(d), lock: isOld(d) || busy(d), old: isOld(d), why: "" });

  /* The status line under a control: waiting, or not confirmed with the value that is still set. */
  const status = (d, k, say, c) => { const v = val(d, k);
    if (v.wait) return fwait(`Waiting for ${d.name} to confirm ${say(v.wait)}…`);
    if (!v.bad) return "";
    const again = fbtn("Try again", fto(`${d.id}.${k}`, v.now, v.bad));
    return `<div class="status-line err" role="status">${d.name} did not confirm ${say(v.bad)}. Still ${say(v.now)}. ${c.lock ? again.replace("<button", "<button disabled") : again}</div>`; };

  /* ---------- DPI ---------- */
  const POS = 1000;
  const toPos = (x, v) => Math.round(POS * Math.log(v / x.min) / Math.log(x.max / x.min));
  const fromPos = (x, p) => Math.min(x.max, Math.max(x.min, Math.round(x.min * (x.max / x.min) ** (p / POS) / x.step) * x.step));
  const num = v => String(v);
  const stepper = (name, v, fx, x, off) => { const b = (t, l, n) => `<button aria-label="${l}" ${off || n < x.min || n > x.max ? "disabled" : ""} data-fx="${fx(n)}">${t}</button>`;
    return `<span class="in-step" role="group" aria-label="${name}">${b("−", `${name}, ${x.step} less`, +v - x.step)}<span class="in-num" role="textbox" tabindex="${off ? -1 : 0}" aria-label="${name}">${num(v)}</span>${b("+", `${name}, ${x.step} more`, +v + x.step)}</span>`; };
  const dpiSlider = (name, k, now, v, x, off, tpl) => `<div class="in-slide"><input type="range" min="0" max="${POS}" value="${toPos(x, v)}" aria-label="${name}" aria-valuetext="${v} DPI" data-inslide="${k}:${now}:${tpl}" data-indpi="1" ${off ? "disabled" : ""}><span class="in-ends"><i>${x.min}</i><i>${x.max}</i></span></div>`;
  const dpiRows = (d, c) => {
    const x = X(d).dpi, v = val(d, "dpi"), k = `${d.id}.dpi`, both = v.now.split("x"), say = t => `${t.replace("x", " × ")} DPI`, sub = "How far the pointer moves. Higher is faster.";
    if (both.length > 1) {   /* the axes differ: set so by another program */
      const one = (i, name) => fr(name, "", stepper(name, both[i], n => fto(k, v.now, i ? `${both[0]}x${n}` : `${n}x${both[1]}`), x, c.lock)) + dpiSlider(name, k, v.now, both[i], x, c.lock, i ? `${both[0]}x@` : `@x${both[1]}`);
      return [fr("DPI now", "This mouse is set to two different values.", `<span class="row-value">${both[0]} × ${both[1]}</span>`), one(0, "Left and right"), one(1, "Forward and back"), status(d, "dpi", say, c)];
    }
    return [fr("DPI now", sub, stepper("DPI now", v.now, n => fto(k, v.now, n), x, c.lock)), dpiSlider("DPI now", k, v.now, v.now, x, c.lock, "@"), status(d, "dpi", say, c)];
  };
  /* The profiles stored in a mouse. Its light under the mouse has the colour of the one in use; a button there changes it too. */
  const LIGHTS = { 1: ["white", "ffffff"], 2: ["red", "ff3b30"], 3: ["green", "34d058"], 4: ["blue", "2f6bff"], 5: ["cyan", "32d5e6"] };
  const profileRows = (d, c) => {
    const v = val(d, "profile"), k = `${d.id}.profile`, why = fv("in.oneprofile", ""), all = why ? [+v.now] : X(d).profiles;
    if (X(d).logi) return kitRow(d, { type: "choice", key: "profile", title: "Profile in use", sub: "Each profile has its own settings, such as DPI and lights. This page shows the one in use.", value: v.now, options: all.map(n => [String(n), `Profile ${n}`]), words: t => `profile ${t}` }, c);
    if (why) return [fr("Profile in use", why, `<span class="row-value">Profile ${v.now}${why.startsWith("It did not say") ? "" : ` · ${LIGHTS[v.now][0]} light`}</span>`)];
    return [fr("Profile in use", "Each profile has its own settings, such as DPI and lights. This page shows the one in use."),
      `<div class="f-pick"><span class="chips">${all.map(n => { const on = String(n) === v.now, t = `Profile ${n} · ${LIGHTS[n][0]} light`; return `<button class="chip in-prof ${v.wait === String(n) ? "pending" : ""}" aria-label="Profile in use: ${t}" aria-pressed="${on}" ${on ? "" : `data-fx="${fto(k, v.now, String(n))}"`} ${c.lock ? "disabled" : ""}><i style="background:#${LIGHTS[n][1]}"></i>${t}</button>`; }).join("")}</span></div>`,
      status(d, "profile", t => `profile ${t}`, c)];
  };
  const stages = t => { const [l, a] = t.split("@"); return { list: l.split(","), at: +a }; };
  const stagesRows = (d, c) => {
    const x = X(d).dpi, v = val(d, "stages"), k = `${d.id}.stages`, now = stages(v.now), wait = v.wait && stages(v.wait);
    const say = t => { const s = stages(t), o = stages(v.now); return s.list.join() === o.list.join() && t !== v.now ? `stage ${s.at + 1} (${s.list[s.at]} DPI)` : `the stages ${s.list.join(", ")}`; };
    const stillSay = t => v.bad && stages(v.bad).list.join() === now.list.join() ? `stage ${now.at + 1} (${now.list[now.at]} DPI)` : `${stages(t).list.join(", ")}`;
    const line = v.bad ? status(d, "stages", say, c).replace(`Still ${say(v.now)}.`, `Still ${stillSay(v.now)}.`) : status(d, "stages", say, c);
    const edit = fv("in.edit", "");
    if (edit) {
      const e = stages(edit), put = (l, a) => ui("edit", `${l.join(",")}@${Math.min(a, l.length - 1)}`), same = edit === v.now;
      const rows = e.list.map((n, i) => `<div class="in-edit"><span class="in-stno">${i + 1}</span>${dpiSlider(`Stage ${i + 1}`, "in.edit", "", n, x, 0, `${e.list.map((y, j) => j === i ? "@" : y).join(",")}#${e.at}`).replace("in-slide", "in-slide bare")}${stepper(`Stage ${i + 1}`, n, m => put(e.list.map((y, j) => j === i ? m : y), e.at), x)}
        ${x.fixed ? "" : `<button class="f-ico" aria-label="Remove stage ${i + 1}" title="${+val(d, "profile").now > 1 ? "This profile always has five stages" : e.list.length === 1 ? "The mouse needs at least one stage" : `Remove stage ${i + 1}`}" ${e.list.length === 1 || +val(d, "profile").now > 1 ? "disabled" : ""} data-fx="${put(e.list.filter((_, j) => j !== i), e.at > i ? e.at - 1 : e.at)}">${I.trash}</button>`}</div>`).join("");
      const five = +val(d, "profile").now > 1, full = e.list.length >= x.stages, next = Math.min(x.max, +e.list.at(-1) * 2);
      return [fr("DPI stages", five ? `The DPI button goes through these. Profile ${val(d, "profile").now} always has five: their values can be changed, and none added or removed.` : x.fixed ? `The DPI button goes through these. Their values can be changed, and their number stays ${e.list.length}.` : `The DPI button goes through these. This mouse holds up to ${x.stages}.`, x.fixed ? "" : `<button class="btn small" ${full || five ? "disabled" : ""} data-fx="${put([...e.list, next], e.at)}">Add a stage</button>`), rows,
        `<div class="in-foot"><span>${same ? "Nothing is changed yet." : "Not sent yet. The mouse gets the whole list when you save."}</span><button class="btn small" data-fx="in.edit:::">Cancel</button><button class="btn small primary" ${same ? "disabled" : ""} data-insave="${k}:${v.now}:${edit}">Save</button></div>`];
    }
    return [fr("DPI stages", fv("in.first", "") ? "This mouse does not tell which one is in use." : "The DPI button goes through these. Choose one to use it now.", `<button class="btn small" ${c.lock ? "disabled" : ""} data-fx="${ui("edit", v.now)}">${x.fixed || +val(d, "profile").now > 1 ? "Change…" : "Add or change…"}</button>`),
      `<div class="in-stages" role="group" aria-label="DPI stages">${now.list.map((n, i) => { const cur = !fv("in.first", "") && i === now.at, pend = wait && wait.at === i && !cur && wait.list.join() === now.list.join();
        return `<button class="in-stage ${pend ? "pending" : ""}" aria-pressed="${cur}" aria-label="Stage ${i + 1}, ${n} DPI" ${c.lock || fv("in.first", "") ? "disabled" : cur ? "" : `data-fx="${fto(k, v.now, `${now.list.join(",")}@${i}`)}"`}><small>${cur ? "✓ " : ""}Stage ${i + 1}</small><b>${n}</b></button>`; }).join("")}</div>`, line];
  };

  /* ---------- Lighting ---------- */
  const lightOf = t => { const [e, colour, speed, second] = t.split("/"); return { e, colour, speed, second }; };
  const lightRows = (d, c) => {
    const x = X(d), zones = Object.keys(x.zones), z = zones.includes(fv("in.zone", "")) ? fv("in.zone") : zones[0];
    x.vals["light." + z] ??= x.zones[z].join("/");
    const key = "light." + z, k = `${d.id}.${key}`, v = val(d, key), l = lightOf(v.now), uses = USES[l.e], enc = o => { const n = { ...l, ...o }; return `${n.e}/${n.colour}/${n.speed}${n.second ? "/" + n.second : ""}`; };
    const colourName = h => (SWATCH.find(s => s[0] === h) || [0, "#" + h])[1];
    const say = t => { const n = lightOf(t), was = lightOf(v.now); return v.wait === t || v.bad === t ? n.e !== was.e ? EF[n.e] : n.colour !== was.colour ? colourName(n.colour) : `speed ${n.speed} of ${x.speeds}` : (() => { const o = lightOf(v.wait || v.bad || t); return o.e !== n.e ? EF[n.e] : o.colour !== n.colour ? colourName(n.colour) : `speed ${n.speed} of ${x.speeds}`; })(); };
    const w = v.wait ? lightOf(v.wait) : {};
    const tabs = zones.length > 1 ? `<div class="in-zones" role="group" aria-label="Part of the ${word(d)}">${zones.map(q => { x.vals["light." + q] ??= x.zones[q].join("/"); const o = lightOf(val(d, "light." + q).now), dot = o.e === "off" ? "none" : USES[o.e].includes("colour") ? "#" + o.colour : "conic-gradient(#ff3b30,#ffd60a,#34d058,#32d5e6,#2f6bff,#a855f7,#ff3b30)";
      return `<button class="in-zone" aria-pressed="${q === z}" ${q === z ? "" : `data-fx="${ui("zone", q)}"`}><i style="background:${dot}"></i><span>${ZONE[q]}<small>${EF[o.e]}</small></span></button>`; }).join("")}</div>` : "";
    const ro = x.lightRO || fv("in.ro", "") === "light" && "Only one source says how to change it on this model.";
    if (ro) return [tabs, fr("Effect", ro, `<span class="row-value">${EF[l.e]}</span>`), fr("Brightness", ro, `<span class="row-value">${val(d, "bri." + z).now}%</span>`)];
    const odd = l.e === "other" ? `<div class="status-line">Effect: another effect. No option is selected.</div>` : "";
    const own = fv("in.colour", ""), unknown = l.colour === "none";
    const colour = !uses.includes("colour") ? "" : `<div class="row noicon side"><span class="row-main"><span class="row-title">Colour</span>${unknown ? `<span class="row-sub">The ${word(d)} has not said which colour is on, so none is marked.</span>` : ""}</span><span class="row-value">${unknown ? "—" : colourName(l.colour)}</span></div>
      <div class="in-colours" role="group" aria-label="Colour">${SWATCH.map(([h, n]) => `<button class="in-sw ${w.colour === h && w.colour !== l.colour ? "pending" : ""}" style="--sw:#${h}" aria-label="${n}" title="${n}" aria-pressed="${h === l.colour}" ${c.lock ? "disabled" : h === l.colour ? "" : `data-fx="${fto(k, v.now, enc({ colour: h }))}"`}></button>`).join("")}
        <button class="btn small" aria-expanded="${!!own}" ${c.lock ? "disabled" : ""} data-fx="${own ? "in.colour:::" : ui("colour", unknown ? "ffffff" : l.colour)}">Other colour…</button></div>
      ${own ? `<div class="in-own"><span class="in-own-sw" style="background:#${own}" role="img" aria-label="The colour you are choosing"></span><div>${["Red", "Green", "Blue"].map((n, i) => { const p = own.match(/../g), dec = parseInt(p[i], 16); return `<label class="in-rgb"><span>${n}</span><input type="range" min="0" max="255" value="${dec}" aria-label="${n}" data-inhex="${i}"><b>${dec}</b></label>`; }).join("")}</div><div class="in-own-end"><span class="in-num" role="textbox" tabindex="0" aria-label="Colour as a code">#${own}</span><button class="btn small primary" data-insave="${k}:${v.now}:${enc({ colour: own })}">Use it</button></div></div>` : ""}`;
    /* Only for two colours in turn: the same swatches once more. */
    const second = !uses.includes("second") ? "" : `<div class="row noicon side"><span class="row-main"><span class="row-title">Second colour</span></span><span class="row-value">${colourName(l.second || "2f6bff")}</span></div>
      <div class="in-colours" role="group" aria-label="Second colour">${SWATCH.map(([h, n]) => `<button class="in-sw" style="--sw:#${h}" aria-label="${n}" title="${n}" aria-pressed="${h === (l.second || "2f6bff")}" ${c.lock ? "disabled" : h === (l.second || "2f6bff") ? "" : `data-fx="${fto(k, v.now, enc({ second: h }))}"`}></button>`).join("")}
        <button class="btn small" ${c.lock ? "disabled" : ""}>Other colour…</button></div>`;
    const speed = uses.includes("speed") && x.speeds && (!x.timed || x.timed.includes(l.e)) ? fr("Speed", "", `<span class="row-value">${l.speed} of ${x.speeds}</span>`) + `<div class="slider-row"><input type="range" min="0" max="${x.speeds}" value="${l.speed}" aria-label="Speed" aria-valuetext="${l.speed} of ${x.speeds}" data-inslide="${k}:${v.now}:${l.e}/${l.colour}/@" ${c.lock ? "disabled" : ""}></div>` : "";
    return [tabs, `<div class="row noicon side"><span class="row-main"><span class="row-title">Effect</span></span></div><div class="f-pick"><span class="chips">${x.effects.map(e => `<button class="chip ${w.e === e && e !== l.e ? "pending" : ""}" aria-label="Effect: ${EF[e]}" aria-pressed="${e === l.e}" ${e === l.e ? "" : `data-fx="${fto(k, v.now, enc({ e, colour: l.colour || "34d058" }))}"`} ${c.lock ? "disabled" : ""}>${EF[e]}</button>`).join("")}</span></div>`, odd,
      colour, second, speed, status(d, key, say, c), ...x.logi ? [] : kitRow(d, { type: "slider", key: "bri." + z, title: "Brightness", value: X(d).vals["bri." + z], min: 0, max: 100, words: b => b + "%" }, c)];
  };

  /* ---------- What a key or button does ---------- */
  const K = (s) => s.split(" ").map(t => { const [l, w, id, full] = t.split("|"); return { l: l.replace("_", " "), w: +(w || 1), id: id || l.toLowerCase(), full: (full || l).replaceAll("_", " ") }; });
  const ROWS = [
    K("Esc||esc|Escape F1 F2 F3 F4 F5 F6 F7 F8 F9 F10 F11 F12 Prt||prt|Print_Screen Del||del|Delete Home"),
    K("`||grave|Backquote 1 2 3 4 5 6 7 8 9 0 -||minus|Minus =||equal|Equals Backspace|2|bksp PgUp||pgup|Page_Up"),
    K("Tab|1.5 Q W E R T Y U I O P [||lbr|Left_bracket ]||rbr|Right_bracket \\|1.5|bsl|Backslash PgDn||pgdn|Page_Down"),
    K("Caps|1.75|caps|Caps_Lock A S D F G H J K L ;||semi|Semicolon '||quote|Quote Enter|2.25 End"),
    K("Shift|2.25|lshift|Left_Shift Z X C V B N M ,||comma|Comma .||dot|Full_stop /||slash|Slash Shift|1.75|rshift|Right_Shift ↑||up|Up Ins||ins|Insert"),
    K("Ctrl|1.25|lctrl|Left_Ctrl Win|1.25|super|Left_Win Alt|1.25|lalt|Left_Alt Space|6.25 Alt||ralt|Right_Alt Fn Ctrl||rctrl|Right_Ctrl ←||left|Left ↓||down|Down →||right|Right")];
  const ROWS60 = [K("Esc||esc|Escape 1 2 3 4 5 6 7 8 9 0 -||minus|Minus =||equal|Equals Backspace|2|bksp"), ROWS[2].slice(0, 14), ROWS[3].slice(0, 13),
    K("Shift|2.25|lshift|Left_Shift Z X C V B N M ,||comma|Comma .||dot|Full_stop /||slash|Slash Shift|2.75|rshift|Right_Shift"),
    K("Ctrl|1.25|lctrl|Left_Ctrl Win|1.25|super|Left_Win Alt|1.25|lalt|Left_Alt Space|6.25 Alt|1.25|ralt|Right_Alt Fn|1.25 Menu|1.25 Ctrl|1.25|rctrl|Right_Ctrl")];
  const VIA = [..."QWERTYUIOPASDFGHJKLZXCVBNM12345"].map((l, i) => ({ l: l, w: 1, id: "k" + i, full: `Row ${Math.floor(i / 12) + 1}, column ${i % 12 + 1}: ${l}` }));
  const VIAROWS = [VIA.slice(0, 14), VIA.slice(14, 28), [...VIA.slice(28), ...Array.from({ length: 11 }, () => null)]];
  /* The 60HE+ reports matrix order. Show a list of equal-width keys, fourteen to a row. */
  const listed60 = [...ROWS60.slice(0, 4).flat(),
    ...K("Ctrl||lctrl|Left_Ctrl Win||super|Left_Win Alt||lalt|Left_Alt Space Alt||ralt|Right_Alt Win||rsuper|Right_Win Fn Ctrl||rctrl|Right_Ctrl")];
  const WOOTROWS = Array.from({length: Math.ceil(listed60.length / 14)}, (_, row) =>
    Array.from({length: 14}, (_, i) => {
      const key = listed60[row * 14 + i];
      return key ? { ...key, l: key.id === "bksp" ? "Back…" : key.l, w: 1 } : null;
    }));
  const Q1ROWS = [K("Q W E R T Y U I O P A S D F"), K("G H J K L Z X C V B N M 1 2")];
  const rowsOf = d => d.id === "inwooting" ? WOOTROWS : d.id === "inq1he" ? Q1ROWS : X(d).layers ? VIAROWS : X(d).small ? ROWS60 : ROWS;
  const KEYS = Object.fromEntries(ROWS.flat().map(k => [k.id, k]));
  const SHORT = { "Left Ctrl": "Ctrl", "Right Ctrl": "Ctrl", "Volume up": "Vol+", "Volume down": "Vol−", "Play or pause": "Play", "Does nothing": "None", "Next track": "Next", "Previous track": "Prev", "Caps Lock": "Caps", "Left Shift": "Shift", "Left Alt": "Alt" };
  /* A Basilisk V3 Pro: name, what it does when new, its place in the drawing, and why it cannot be changed. */
  const MAIN = "the main buttons and the wheel stay as they are", UNSETTLED = "the sources do not agree on what this button is";
  const BUTTONS = [["left", "Left button", "Left click", 104, 82, MAIN], ["right", "Right button", "Right click", 196, 82, MAIN], ["press", "Wheel click", "Middle click", 150, 108], ["rear", "Back button", "Back", 66, 224], ["front", "Forward button", "Forward", 66, 178], ["thumb", "Thumb button", "Changes the DPI", 48, 138],
    ["tiltl", "Wheel tilt left", "Repeats while held", 126, 134], ["tiltr", "Wheel tilt right", "Repeats while held", 174, 134], ["mid", "DPI button", "Changes the DPI", 150, 168], ["up", "Wheel up", "Scroll up", 0, 0, MAIN], ["down", "Wheel down", "Scroll down", 0, 0, MAIN],
    ["mode", "Wheel mode button", "Switches the wheel mode", 0, 0, UNSETTLED], ["prof", "Profile button", "Changes the profile", 0, 0, UNSETTLED]];
  /* A G502 X, by the profile it leaves the factory with. */
  const MAINS = "the main buttons stay as they are";
  const G502X = [["left", "Left button", "Left click", MAINS], ["right", "Right button", "Right click", MAINS], ["press", "Wheel click", "Middle click"], ["rear", "Back button", "Back"], ["shift", "DPI shift button", "Changes the DPI"], ["front", "Forward button", "Forward"],
    ["tiltl", "Wheel tilt left", "Scrolls sideways"], ["tiltr", "Wheel tilt right", "Scrolls sideways"], ["prof", "Profile button", "Changes the profile"], ["up", "DPI up button", "Changes the DPI"], ["down", "DPI down button", "Changes the DPI"]].map(([id, name, does, why]) => [id, name, does, 0, 0, why]);
  const POPV3 = ["left", "right", "press", "rear", "front", "mid", "up", "down"].map(id => BUTTONS.find(b => b[0] === id)).map(([id, name, does, , , why]) => [id, name, does, 0, 0, why]);
  const layer2 = d => POP.second(X(d)) && fv("in.layer", "1") === "2";
  const buttonsIn1 = d => X(d).logi ? G502X : POP.second(X(d)) ? POPV3 : BUTTONS;
  const buttons = d => layer2(d) ? buttonsIn1(d).map(([id, name, does, x, y, why]) => ["2." + id, name, why ? does : "Does nothing", x, y, why]) : buttonsIn1(d);
  /* OtherAction: shown, never offered. */
  const OTHER = ["Changes the DPI", "Changes the profile", "Scrolls sideways", "Switches the wheel mode", "Makes other keys do something else while held", "Repeats while held", "Plays a macro", "Does more than one thing, by how it is pressed", "Does something Device Center does not know"];
  const LISTS = {
    keys: ["Special keys", ["Escape", "Tab", "Caps Lock", "Enter", "Backspace", "Delete", "Space", "Left Ctrl", "Left Shift", "Left Alt", "Left Win", "Right Ctrl", "Right Shift", "Right Alt", "Home", "End", "Page Up", "Page Down", "Up", "Down", "Left", "Right"]],
    letters: ["Letters, digits", [..."ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789"]],
    fkeys: ["F keys", Array.from({ length: 24 }, (_, i) => "F" + (i + 1))],
    media: ["Media", ["Mute", "Volume down", "Volume up", "Play or pause", "Previous track", "Next track", "Stop"]],
    mouse: ["Mouse", ["Left click", "Right click", "Middle click", "Back", "Forward", "Scroll up", "Scroll down"]],
    layer: ["Layers", []], hold: ["Tap and hold", []], several: ["Several keys", []],
    none: ["Nothing", ["Does nothing"]]
  };
  const parse = (t, sep) => Object.fromEntries((t || "").split(sep).filter(p => p.includes("=")).map(p => p.split("=")));
  const join = (o, sep) => Object.entries(o).map(([a, b]) => `${a}=${b}`).join(sep) || "-";
  const low = t => t[0].toLowerCase() + t.slice(1);
  const partsOf = d => X(d).kind === "mouse" ? Object.fromEntries(buttons(d).map(([id, full, orig, , , why]) => [id, { full, orig, why }]))
    : Object.fromEntries(rowsOf(d).flat().filter(Boolean).map(k => [k.id, X(d).layers && LAY.on(d) ? LAY.part(d, k, parse(val(d, "map").now, "~")) : { full: k.full, orig: k.id === "fn" ? OTHER[3] : X(d).layers ? k.l : k.full, why: k.id === "fn" ? "the Fn key always stays the Fn key" : fv("in.fixed", "") ? "no second source changed the keys of this keyboard" : null }]));
  const thing = d => X(d).kind === "mouse" ? "button" : "key";
  const board = (cell, rows = ROWS) => `<div class="in-board" role="group" aria-label="The keyboard">${rows.map(r => `<div>${r.map(k => { if (!k) return `<span style="flex:1 1 0"></span>`; const c = cell(k); return `<button class="in-key ${c.cls || ""}" style="flex:${k.w} 1 0;${c.style || ""}" aria-pressed="${!!c.on}" aria-label="${c.aria}" title="${c.aria}" ${c.fx ? `data-fx="${c.fx}"` : ""}>${c.html}</button>`; }).join("")}</div>`).join("")}</div>`;
  const mouseArt = (sel, map) => `<svg class="in-mouse" viewBox="0 0 300 390" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="2.4" stroke-linecap="round" stroke-linejoin="round">
    <path d="M150 34c56 0 78 34 78 96 0 34 6 60 6 108 0 74-32 122-84 122S66 312 66 238c0-30 4-46 4-68 0-88 24-136 80-136z" fill="var(--in-body)"/>
    <path d="M150 34v44M150 190v16M72 198c30 14 126 14 156 0" opacity=".6"/><rect x="137" y="78" width="26" height="62" rx="13" fill="var(--in-body)"/><path d="M143 92h14M143 126h14" opacity=".5"/><rect x="141" y="154" width="18" height="28" rx="8"/>
    <path d="M60 158c-6 12-7 26-6 40l14 2c-1-14 0-28 4-40zM54 204c0 14 2 28 6 42l12-4c-3-12-4-24-4-36zM58 116c-10 8-16 22-18 38l14 2c2-12 6-22 14-28z" fill="var(--in-body)"/>
    <path d="M124 292c10 12 42 12 52 0" opacity=".5"/>
    ${BUTTONS.map(([id, , , x, y], i) => !x ? "" : `<g class="in-dot ${id === sel ? "on" : ""} ${id in map ? "changed" : ""}" data-fx="${ui("key", id)}"><circle cx="${x}" cy="${y}" r="12"/><text x="${x}" y="${y + 4}" text-anchor="middle">${i + 1}</text></g>`).join("")}</svg>`;
  const mapSay = (d, v) => t => { const a = parse(v.now, "~"), b = parse(t === v.now ? v.wait || v.bad : t, "~"), P = partsOf(d), ids = [...new Set([...Object.keys(a), ...Object.keys(b)])].filter(i => a[i] !== b[i]);
    if (ids.length !== 1) return t === v.now ? "as before" : `the originals`;
    const here = parse(t, "~"), id = ids[0]; return t === v.now ? here[id] || P[id].orig : here[id] ? `${P[id].full} as ${here[id]}` : `the original of ${P[id].full}`; };
  /* Copies made under another name: at another port, or of another keyboard of the model. Nothing can be changed before one is chosen, and
     none is chosen in advance (approved 2026-12-23 by the coordinator). */
  /* The settings a Logitech mouse stores with its buttons, that were changed too. */
  const beside = d => X(d).logi && fv("in.beside", "") ? "the DPI stages and the polling rate" : "";
  const older = d => { const n = +fv("in.older", "0"), t = thing(d); if (!n) return "";
    const all = [["3 December, 14:29", 2], ["28 November, 09:12", 5]].slice(0, n), it = word(d);
    return `<div class="group-title">Which ones are the original?</div><div class="group">
      <div class="in-older">The ${t}s of a ${it} of this model were saved before, and some of them differ now. Until you choose, nothing can be changed here. No copy is deleted. You are asked only once.</div>
      ${all.map(([at, k]) => row({ title: `As saved on ${at}`, sub: `${k} ${t}s differ now`, right: `<button class="btn small" aria-label="Use the copy of ${at}">Use this copy</button>` })).join("")}
      ${row({ title: "As they are now", sub: "A new copy is made of what they do now", right: `<button class="btn small">Use these</button>` })}</div>`; };
  const layerPick = d => { if (X(d).presses) { const on = fv("in.layer", "1");
      return `<div class="in-cats"><span class="seg g wrap" role="group" aria-label="Which press">${[["1", "First press"], ["2", "Second press, further down"]].map(([i, l]) => `<button class="${i === on ? "on" : ""}" aria-pressed="${i === on}" ${i === on ? "" : `data-fx="${ui("layer", i)}"`}>${l}</button>`).join("")}</span></div>`; }
    const n = X(d).layers; if (!n) return ""; const on = +fv("in.layer", "1");
    return `<div class="in-cats"><span class="seg g wrap" role="group" aria-label="Layer">${Array.from({ length: n }, (_, i) => `<button class="${i + 1 === on ? "on" : ""}" aria-pressed="${i + 1 === on}" ${i + 1 === on ? "" : `data-fx="${ui("layer", i + 1)}"`}>Layer ${i + 1}</button>`).join("")}</span></div>`; };
  const CHOOSE = "Choose above which ones are the original.";
  /* A keyboard that goes through several profiles of its own and lets the one in use be changed from here (MCHOSE). */
  const profilePick = d => { const on = fv("in.profile", ""); if (!on) return "";
    return `<div class="group-title">Profile</div><div class="group"><div class="in-older">Each profile has its own keys and depths. This page shows the one in use. As far as we know, nobody has tried to change it on this model yet. A change counts only when the keyboard confirms it.</div><div class="in-cats"><span class="seg g wrap" role="group" aria-label="Profile in use">${["1", "2", "3"].map(i => `<button class="${i === on ? "on" : ""}" aria-pressed="${i === on}" ${i === on ? "" : `data-fx="${ui("profile", i)}"`}>Profile ${i}</button>`).join("")}</span></div></div>`; };
  const keysPage = d => {
    const c = ctx(d), v = val(d, "map"), other = !!fv("in.other", ""), map = other || (LAY.on(d) && +fv("in.layer", "1") > 1) ? {} : parse(v.now, "~"), wait = v.wait ? parse(v.wait, "~") : null, P = other ? Object.fromEntries(Object.entries(partsOf(d)).map(([i, p]) => [i, { ...p, why: "the keyboard can be using another profile than the one that was changed" }])) : partsOf(d), t = thing(d), mouse = t === "button", k = `${d.id}.map`, title = `What each ${t} does`, st = fv("in.keys", "");
    if (st === "reading") return `<div class="group-title">${title}</div><div class="group" aria-busy="true">${[150, 110, 170, 130, 90].map(n => `<div class="row noicon"><span class="row-main">${sk(n, 12, 6)}</span>${sk(70, 12, 6)}</div>`).join("")}${vh(`${title}: not read yet`)}</div><p class="footnote">Waiting for the ${word(d)} to say what its ${t}s do. This can take some seconds.</p>`;
    if (st === "error") return `<div class="banner warn" role="status">${I.warn}<span class="grow"><b>Device Center could not read the ${t}s of this ${word(d)}.</b> The device does not answer. It is tried again every minute.</span></div>`;
    const locked = c.lock || !!+fv("in.older", "0"), all = Object.keys(P), fixed = all.every(i => P[i].why), sel = fv("in.key", layer2(d) ? "2.rear" : mouse ? X(d).own ? "rear" : X(d).logi ? "shift" : "tiltl" : X(d).layers ? "k1" : "caps"), now = map[sel] || P[sel].orig, n = Object.keys(map).length, nAll = new Set([...Object.keys(map), ...(X(d).deep ? Object.keys(parse(val(d, "depth").now, ",")) : [])]).size;
    const set = to => { const m = { ...map }; if (to === P[sel].orig) delete m[sel]; else m[sel] = to; return fto(k, v.now, join(m, "~")); };
    const own = X(d).own || [], LIST = { ...LISTS, own: ["DPI and more", own], acts: ["Actions", []], macs: ["Macros", []] };
    const cats = [...(mouse ? ["mouse"] : []), ...(own.length ? ["own"] : []), ...(ACN.button.on() ? ["acts"] : []), ...(ACN.button.macro() ? ["macs"] : []), ...(mouse ? ["media", "keys"] : ["keys"]), "letters", "fkeys", ...(mouse ? [] : ["media"]), ...(!mouse && LAY.on(d) ? ["layer", "hold"] : []), ...(!mouse && LAY.more() ? ["mouse", "several"] : []), "none"];
    const cat = cats.includes(fv("in.cat", "")) ? fv("in.cat") : cats.find(q => LIST[q][1].includes(now)) || cats[0];
    const all13 = buttons(d), drawn = all13.filter(q => q[3]).length;
    const draw = mouse ? `<div class="in-pair">${drawn ? mouseArt(sel, map) : ""}<div class="in-list" role="group" aria-label="The buttons">${all13.map(([id, full, orig, , , why], i) => `<button aria-pressed="${id === sel}" ${id === sel ? "" : `data-fx="${ui("key", id)}"`}><i>${i + 1}</i><span>${full}<small class="${id in map ? "changed" : ""}">${ACN.button.cell(map[id] || orig)}${id in map ? " · changed" : why ? " · can't be changed" : ""}</small></span></button>`).join("")}</div></div>`
      : board(q => { const ch = map[q.id]; return { on: q.id === sel, cls: `${ch ? "changed" : ""} ${wait && wait[q.id] !== map[q.id] ? "pending" : ""}`, aria: `${q.full}${ch ? `, changed to ${ch}` : ""}`, fx: q.id === sel ? "" : ui("key", q.id), html: `<span>${LAY.on(d) && +fv("in.layer", "1") > 1 ? "▽" : ch ? LAY.brief(ch) || SHORT[ch] || LAY.short(ch) || ch : LAY.on(d) ? LAY.short(P[q.id].orig) || q.l : q.l}</span>` }; }, rowsOf(d));
    const still = mapSay(d, v), want = wait ? wait[sel] || P[sel].orig : null, why = P[sel].why, does = now === LAY.BELOW ? `the ${low(now)}` : OTHER.includes(now) ? low(now) : now === "Does nothing" ? "nothing" : now, was = P[sel].orig;
    const choose = why ? "" : `<div class="in-cats"><span class="seg g wrap" role="group" aria-label="Kind of action">${cats.map(q => `<button class="${q === cat ? "on" : ""}" aria-pressed="${q === cat}" ${q === cat ? "" : `data-fx="${ui("cat", q)}"`}>${LIST[q][0]}</button>`).join("")}</span></div>
        ${cat === "several" ? LAY.several(now, want, set, locked, { ui, LISTS }) : cat === "layer" || cat === "hold" ? LAY.body(cat, now, want, set, locked) : cat === "acts" ? ACN.button.body() : `<div class="f-pick"><span class="chips ${cat === "letters" || cat === "fkeys" ? "in-small" : ""}">${LIST[cat][1].map(a => `<button class="chip ${want === a && a !== now ? "pending" : ""}" aria-label="${P[sel].full}: ${a}" aria-pressed="${a === now}" ${a === now ? "" : `data-fx="${set(a)}"`} ${locked ? "disabled" : ""}>${a}</button>`).join("")}</span></div>`}`;
    const foot = isOld(d) ? `Values from 14:29. ${offNote(d)}` : fixed ? `${other ? "Some keys do neither what they did at first nor what you changed them to. This keyboard has several profiles and doesn't say which one it uses, so nothing is changed here. Choose the profile you changed first, or undo what another program changed. " : ""}Each ${t} shows what the ${word(d)} last said.` : `${X(d).presses ? "The keyboard forgets this when it is unplugged." : fv("in.forgets", "") ? `The ${word(d)} can forget a change when it is switched off.` : `The ${word(d)} keeps this itself, in the profile in use, also on another computer.`} Device Center never reads what you ${mouse ? "click" : "type"}: you choose from the list. Letters are those of a US keyboard.${fv("in.untried", "") ? ` As far as we know, nobody has tried to change a ${t} of this model yet. A change counts only when the ${word(d)} confirms it.` : X(d).keysOnly ? ` As far as we know, nobody has tried to turn a key off or make it a media key on this model yet. A change counts only when the ${word(d)} confirms it.` : ""}`;
    return `${banner(d)}${older(d)}${profilePick(d)}<div class="group-title">${title}</div><div class="group">${layerPick(d)}${POP.second(X(d)) ? POP.layerNote(map, layer2(d) ? 2 : 1) : ""}<div class="in-draw">${draw}</div>
        <div class="in-legend">${n ? "<i></i>" : ""}${n ? `${n} changed` : fixed || +fv("in.older", "0") ? "" : "Nothing is changed here"}<span>${mouse ? drawn ? `Choose a button in the drawing or in the list. ${drawn + 1} to ${all13.length} are only in the list.` : "Choose a button." : X(d).layers ? "Choose a key. They are in the order of a list, not as on the keyboard." : "Choose a key in the drawing."}</span></div></div>
      <div class="group-title">${P[sel].full}</div><div class="group">
        ${fr(`Does now: ${ACN.button.now() || does}`, why ? `It can't be changed here: ${why}.` : !(sel in map) ? +fv("in.older", "0") ? CHOOSE : "Not changed here." : was === LAY.BELOW ? `The original: the ${low(was)}.` : OTHER.includes(was) ? `The original: ${low(was)}.` : `The original is ${was}.`, why ? "" : `<button class="btn small in-back" ${locked || !(sel in map) ? "disabled" : ""} data-fx="${set(was)}">${ICO.back}Put the original back</button>`)}
        ${+fv("in.unstored", "0") ? `<div class="status-line">It works now. The mouse did not say that it stored it, so it may be gone after you unplug the mouse or switch it off.</div>` : ""}
        ${status(d, "map", still, c)}${LAY.on(d) && !why ? LAY.note(now, was) : ""}${ACN.button.line()}${choose}</div>
      ${fixed ? "" : `<div class="group-title"> </div><div class="group">${row({ title: `Put every original back…`, sub: +fv("in.older", "0") ? CHOOSE : X(d).deep && nAll ? `${nAll} keys changed: what they do, or how deep they go` : beside(d) ? `Changed: ${n ? `${n} ${t}${n > 1 ? "s" : ""}, ` : ""}${beside(d)}` : n ? `${n} ${t}${n > 1 ? "s" : ""} changed` : "Nothing is changed here", danger: (!!nAll || !!beside(d)) && !locked, act: (nAll || beside(d)) && !locked ? "in-map" : "" })}</div>`}
      <p class="footnote">${foot}${LAY.on(d) && !isOld(d) ? LAY.FOOT : ""}${mouse || isOld(d) ? "" : LAY.NEW()}${ACN.button.on() ? " " + ACN.button.foot() : ""}</p>`;
  };

  /* ---------- How deep each key must go: one key, or several (magnetic.js). Without InputKeys::limits it is only read. ---------- */
  const deepPage = d => { const TOP = X(d).top || 3.4;
    const fine = d.id === "inq1he", scale = fine ? 100 : 10;
    if (X(d).deep && MAG.chosen() !== "one") return MAG.page(d, { ctx, val, ui, parse, join, board, rowsOf, partsOf, banner, isOld, offNote, ICO });
    const c = ctx(d), v = val(d, "depth"), at = depthOf(v.now), sel = fv("in.key", "w"), one = at(sel), P = partsOf(d), y = p => 26 + p * 22, can = X(d).deep, locked = c.lock || !!+fv("in.older", "0"), k = `${d.id}.depth`;
    const ids = rowsOf(d).flat().filter(Boolean).map(q => q.id), n = ids.filter(i => at(i) !== ORIG).length, keys = Object.keys(parse(val(d, "map").now, "~")), both = new Set([...keys, ...ids.filter(i => at(i) !== ORIG)]).size;
    const put = to => join(Object.fromEntries(ids.map(i => [i, i === sel ? to : at(i)]).filter(([, x]) => x !== ORIG)), ",");
    const wants = v.wait ? depthOf(v.wait) : null, first = v.wait || v.bad, moved = first ? ids.find(i => depthOf(first)(i) !== at(i)) : null;
    const say = t => t === v.now ? `${at(moved)} mm` : depthOf(t)(moved) === ORIG ? `the original depth of ${P[moved].full}` : `${P[moved].full} at ${depthOf(t)(moved)} mm`;
    const side = `<svg class="in-side" viewBox="0 0 150 120" role="img" aria-label="A key counts as pressed after ${one}${can ? ` of ${TOP}` : ""} millimetres" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M30 26l6-16h46l6 16z" fill="var(--in-body)"/><path d="M59 26v10" opacity=".5"/><path d="M20 ${y(0)}h78${can ? `M20 ${y(TOP)}h78` : ""}" opacity=".35"/>
      <rect x="30" y="${y(0)}" width="58" height="${y(+one) - y(0)}" fill="color-mix(in srgb, var(--tone) 30%, transparent)" stroke="none"/><path d="M20 ${y(+one)}h84" stroke="var(--tone)" stroke-width="3"/><text x="110" y="${y(+one) + 4}">${one}</text>${+one > .5 ? `<text x="110" y="${y(0) + 4}" class="dim">0</text>` : ""}${can && +one < 2.9 ? `<text x="110" y="${y(TOP) + 4}" class="dim">${TOP}</text>` : ""}</svg>`;
    const slide = can ? `<div class="in-slide"><input type="range" min="${scale / 10}" max="${TOP * scale}" value="${Math.round(one * scale)}" aria-label="Depth of ${P[sel].full}" aria-valuetext="${one} millimetres" data-indeep="${k}:${v.now}" ${locked ? "disabled" : ""}><span class="in-ends"><i>Light touch, 0.1 mm</i><i>All the way, ${TOP} mm</i></span></div>
        <div class="in-foot"><span>${+one <= .3 ? "This shallow, a resting finger can press the key." : ""}</span><button class="btn small in-back" ${locked || one === ORIG ? "disabled" : ""} data-fx="${fto(k, v.now, put(ORIG))}">${ICO.back}Put the original back</button></div>` : "";
    return `${banner(d)}${older(d)}${MAG.profile(d, locked)}${can ? "" : `<div class="banner info" role="status">${I.info}<span class="grow"><b>Key depth can be seen here and not changed yet.</b> Device Center does not know a safe way to set it on this keyboard.</span></div>`}
      <div class="group-title">How deep each key must go</div><div class="group">${can && !+fv("in.older", "0") ? MAG.which(ui) : ""}<div class="in-draw">${board(q => ({ on: q.id === sel, cls: `deep ${can && at(q.id) !== ORIG ? "changed" : ""} ${wants && wants(q.id) !== at(q.id) ? "pending" : ""}`, aria: `${q.full}, ${at(q.id)} millimetres`, fx: q.id === sel ? "" : ui("key", q.id), html: `<span>${q.l}</span><small>${at(q.id)}</small>` }), rowsOf(d))}</div>
        <div class="in-legend">${can && n ? "<i></i>" : ""}${can ? n ? `${n} changed` : "Nothing is changed here" : ""}<span>The number is the depth in millimetres. ${fine ? "The keys are in the order of a list, not as on the keyboard." : "Choose a key for more."}</span></div></div>
      <div class="group-title">${P[sel].full}</div><div class="group"><div class="in-depth">${side}<div>
        ${fr("Counts as pressed after", fine ? one === ORIG ? "Uses the profile default." : "Set for this key. Restoring it brings back the profile default." : can ? one === ORIG ? "Not changed here." : `The original is ${ORIG} mm.` : "", `<span class="row-value in-big">${one} mm</span>`)}${slide}
        ${can ? "" : fr("Rapid trigger", "Also reacts when the key changes direction further down", `<span class="row-value">${+one < 1 ? "On" : "Off"}</span>`)}</div></div>
        ${can ? `${status(d, "depth", say, c)}${UNB.rapid(d, sel, P, val(d, "rapid"), c, locked || !!v.wait)}` : ""}</div>${MAG.deeper(d, sel, one, P[sel].full, locked)}
      ${can ? MAG.ends(d, P[sel].full, val(d, "rapid").now.split(",").includes(sel), locked || !!v.wait) : ""}
      ${can ? `<div class="group-title"> </div><div class="group">${row({ title: "Put every original back…", sub: both ? `${both} key${both > 1 ? "s" : ""} changed: what they do, or how deep they go` : "Nothing is changed here", danger: !!both && !locked, act: both && !locked ? "in-map" : "" })}</div>` : ""}
      <p class="footnote">${isOld(d) ? `Values from 14:29. ${can ? offNote(d) : ""}` : fine ? MAG.profileNote : X(d).presses ? "The keyboard forgets this when it is unplugged. As far as we know, nobody has tried to change how much deeper and for how long. A change counts only when the keyboard confirms it." : can ? "The keyboard keeps this itself, in the profile in use, also on another computer." : "Each key shows what the keyboard last said, for the profile in use."}</p>`;
  };

  const ORIG = "2.0", TOP = 3.4;
  const depthOf = t => { const m = parse(t, ","); return id => m[id] || ORIG; };
  document.addEventListener("change", e => {
    const t = e.target, q = t.dataset || {};
    if (q.indeep) { const i = q.indeep.indexOf(":"), k = q.indeep.slice(0, i), now = q.indeep.slice(i + 1), to = k === "inq1he.depth" ? (t.value / 100).toFixed(2).replace(/0$/, "") : (t.value / 10).toFixed(1), at = depthOf(now), sel = fv("in.key", "w"), m = {};
      Object.keys(KEYS).forEach(id => { const x = id === sel ? to : at(id); if (x !== ORIG) m[id] = x; }); return fxRun(fto(k, now, join(m, ","))); }
    if (q.indepth) { const i = q.indepth.indexOf(":"), k = q.indepth.slice(0, i), now = q.indepth.slice(i + 1), to = k === "inq1he.depth" ? (t.value / 100).toFixed(2).replace(/0$/, "") : (t.value / 10).toFixed(1), at = depthOf(now), raw = MAG.chosen(), ids = (k === "inq1he.depth" ? Q1ROWS : ROWS60).flat().map(q => q.id), sel = raw === "all" ? ids.filter(i => i !== "fn") : raw.split(","), m = {};
      ids.forEach(id => { const x = sel.includes(id) ? to : at(id); if (x !== ORIG) m[id] = x; }); return fxRun(fto(k, now, join(m, ","))); }
    if (q.inhex) { const p = S.f["in.colour"].match(/../g); p[+q.inhex] = (+t.value).toString(16).padStart(2, "0"); S.f["in.colour"] = p.join(""); return render(); }
    if (q.inslide) { const [k, now, tpl] = q.inslide.split(":"), v = q.indpi ? fromPos(DEVICES.inmouse.dpi, +t.value) : t.value;
      if (k === "in.edit") { S.f[k] = tpl.replace("@", v).replace("#", "@"); return render(); }
      const to = tpl.replace("@", v); if (to !== now) fxRun(fto(k, now, to)); }
  });
  document.addEventListener("click", e => { const t = e.target.closest && e.target.closest("[data-insave]"); if (!t) return; const [k, now, to] = t.dataset.insave.split(":"); S.f["in.edit"] = ""; S.f["in.colour"] = ""; fxRun(fto(k, now, to)); });

  /* Keyboard screen. A preview is a local picture. The device never reports its screen. */
  const screen = state => {
    const button = (name, next, primary = false) => `<button class="btn ${primary ? "primary" : ""}" data-fx="${ui("screen", next)}">${name}</button>`;
    const note = "Not yet tested with Device Center. Keep the keyboard plugged in and Device Center open for 30 seconds. A picture left on the screen can cause burn-in. The keyboard can’t confirm what it shows.";
    const path = '<input aria-label="PNG file path" placeholder="PNG file path" style="color:inherit;background:var(--fill);border:0;border-radius:6px;padding:6px 10px;width:100%;min-width:0">';
    const preview = '<svg width="256" height="80" viewBox="0 0 128 40" shape-rendering="crispEdges" role="img" aria-label="Black and white preview"><rect width="128" height="40" fill="black"/><path fill="white" d="M8 33 28 10 43 26 56 15 78 33ZM78 33 105 7 121 33Z"/><circle cx="80" cy="10" r="6" fill="white"/></svg>';
    const clear = fr("Return control to the keyboard", "Use this if a picture stays on the screen.", button("Clear screen", "cleared"));
    const rows = {
      empty: [fr("Drop a PNG here or paste its path below"), fr(path, "", button("Preview", "ready")), clear],
      loading: [fr("Reading PNG…", "", button("Cancel", "empty")), clear],
      ready: [fr("Preview", "128 × 40 pixels", preview), fr("Temporary picture", "", button("Cancel", "empty") + button("Send for 30 seconds", "sent", true)), clear],
      failed: [fr("Drop a PNG here or paste its path below"), fr(path, "", button("Preview", "ready")), '<div class="status-line err">Save it as a PNG first.</div>', clear],
      sending: [fr("Sending picture…", "", button("Cancel", "clearing"))],
      sent: [fr("Picture sent", "The keyboard can’t confirm what it shows.", button("Clear screen", "clearing"))],
      clearing: [fr("Returning control to the keyboard…")],
      cleared: [fr("Drop a PNG here or paste its path below"), fr(path, "", button("Preview", "ready")), fr("Clear request sent", "The keyboard can’t confirm what it shows.", button("Clear screen", "clearing"))],
      error: [fr("Couldn’t return control to the keyboard", "Keep it plugged in and try again.", button("Clear screen", "clearing"))]
    };
    return fgrp("Keyboard screen", rows[state], note);
  };

  /* ---------- The page ---------- */
  /* A mouse that takes all its settings in one block: the block from before can be written back. */
  const BACK = "Put settings back", KEEP = "Keep as it is";
  const KEPT = {
    first: ["info", "Not tried on a real one.", "Nobody is known to have changed a setting on this mouse. Each change writes the whole block of its settings; the old block is saved first.", []],
    back: ["info", "Your old settings are saved.", "They are from before the first change here. Nobody is known to have changed a setting on this mouse.", [BACK]],
    cut: ["warn", "Writing was cut off.", "The mouse may hold only a part of the settings. It may also be another mouse of the same model as before; keeping it as it is then drops the notice for the other one. You can change settings again once you put the old ones back or keep them as they are.", [BACK, KEEP]],
    unknown: ["warn", "Writing was cut off.", "The mouse holds settings that were not written here, so they cannot be put back from here: it may be another mouse than before, or have other firmware now; keeping it as it is then drops the notice for the other one. The old ones stay saved on this computer. You can change settings again once you keep them as they are.", [KEEP]],
    others: ["warn", "Other settings changed too.", "The mouse or another program changed them. Your old settings stay saved on this computer. You can set this one back yourself.", ["Dismiss"]],
    damaged: ["warn", "The saved copy cannot be read.", "You can change settings on this mouse again once you set it aside. It is not deleted: kept-settings/3f9c1a7e5b2d4c80a1f6e9d0b4c27a15.json", ["Set the file aside"]],
  };

  const page = d => {
    const x = X(d), w = word(d), kept = KEPT[fv("in.kept", "")], out = b => hero(d) + banner(d) + (kept ? `<div class="banner ${kept[0]}" role="status">${I.info}<span class="grow"><b>${kept[1]}</b> ${kept[2]}</span>${kept[3].map(b => `<button class="btn small">${b}</button>`).join("")}</div>` : "") + b;
    if (["inapex", "inapexpro"].includes(d.id) && fv("in.screen", "")) {
      const keys = [row({ icon: I.hand, color: d.tone, title: "What each key does", sub: "1 changed", link: true, go: "sub:in-map" })];
      if (x.deep) keys.push(row({ icon: ICO.depth, color: d.tone, title: "How deep each key must go", sub: "0.4 to 2.0 mm", link: true, go: "sub:in-depth" }));
      return out(fgrp("Keys", keys) + screen(fv("in.screen", "")));
    }
    /* Only what its keys do is known. */
    if (x.keysOnly) { const n = Object.keys(parse(val(d, "map").now, "~")).length;
      return out(`${fgrp("Keys", [row({ icon: I.hand, color: d.tone, title: "What each key does", sub: n ? `${n} changed` : "Nothing is changed here", link: true, go: "sub:in-map" })])}<p class="footnote">${isOld(d) ? `Values from 14:29. ${offNote(d)}` : "Device Center knows no other settings of this keyboard yet."}</p>`); }
    if (x.none) return out(`<div class="banner info">${I.info}<span class="grow"><b>This ${w} can't be controlled yet.</b> ${x.pct != null ? "Device Center reads its battery. It" : "Device Center"} does not know a safe way to change its settings, so none are shown. The ${w} works as usual.</span></div>`);
    if (state(d.id) === "reading") return out(`<div class="group-title">Settings</div><div class="group" aria-busy="true">${[150, 110, 170, 130, 90].map(n => `<div class="row noicon"><span class="row-main">${sk(n, 12, 6)}</span>${sk(70, 12, 6)}</div>`).join("")}${vh("Settings: not read yet")}</div><p class="footnote">Waiting for the ${w} to say which settings it has.</p>`);
    if (d.id === "invia" && state(d.id) === "noaccess") return out(ACC.ways(d));
    if (noValues(d)) return out("");
    const c = ctx(d), ro = fv("in.ro", ""), kr = r => kitRow(d, r, c);
    const poll = o => kr({ type: "choice", key: "poll", title: "Polling rate", sub: `How often the ${w} reports to the computer, in times a second`, value: x.vals.poll, options: (x.rates || ["125", "500", "1000"]).map(v => [v, v]), words: v => `${v} a second`, ...o });
    if (d.id === "inironclaw") {
      const stages = ["1", "2", "3"];
      const stage = v => `stage ${v}`;
      const dpi = ["800 DPI", "1600 DPI", "3200 DPI"][stages.indexOf(val(d, "active").now)];
      const recovery = fv("in.ironRecovery", "");
      if (recovery) c.lock = true;
      const warn = recovery ? `<div class="banner warn" role="status">${I.warn}<span class="grow"><b>Hardware mode could not be confirmed</b> The mouse may still be in software mode and clicks may stop. Close iCUE, then refresh the mouse in Device Center or reconnect its cable.</span></div>`
        : c.old ? "" : `<div class="banner warn" role="status">${I.warn}<span class="grow"><b>Changes use software mode</b> The mouse briefly switches to software mode to change brightness or the DPI stage. Clicks may stop until it returns to hardware mode.</span></div>`;
      const foot = recovery ? "Values from 14:32. Changes are off until the mouse answers."
        : c.old ? `Values from 14:29. ${offNote(d)}` : "Every setting shows what the mouse last confirmed. These changes have not been tested on this model with Device Center. A change counts only when the mouse confirms it.";
      return out(`${warn}${fgrp("DPI", [
        ...kr({ type: "value", title: "DPI now", value: dpi, sub: "The current DPI depends on the profile and stage in use." }),
        ...kr({ type: "choice", key: "active", title: "Profile 1 DPI stage", sub: "Choose which DPI stage hardware profile 1 uses", value: x.vals.active, options: stages.map(v => [v, stage(v)]), words: stage })
      ])}${fgrp("Lighting", kr({ type: "slider", key: "bri.whole", title: "Brightness", value: x.vals["bri.whole"], min: 0, max: 100, words: v => `${v}%` }))}
      ${fgrp("Connection", poll({ readOnly: "Changing the polling rate reconnects this mouse." }))}<p class="footnote">${foot}</p>`);
    }
    const sleep = d.id === "inhuntsv2" ? [] : kr(w === "mouse" ? { type: "slider", key: "sleep", title: "Sleep when not used", sub: "Saves the battery. A touch wakes it.", value: x.vals.sleep, min: 60, max: 900, step: 60, words: minutes }
      : { type: "choice", key: "sleep", title: "Sleep when not used", sub: "Minutes until it sleeps. A key wakes it.", value: x.vals.sleep, options: ["0", "60", "120", "300", "600", "1800"].map(s => [s, s === "0" ? "Never" : String(s / 60)]), words: minutes });
    /* One timer for each step and way of connecting (InputField::Sleep). */
    const timers = [["lr", "Lights go off, with the receiver", ["120", "180", "600"]], ["lb", "Lights go off, by Bluetooth", ["120", "180", "600"]], ["dr", "Sleeps, with the receiver", ["600", "1200", "1680", "1800"]], ["db", "Sleeps, by Bluetooth", ["600", "1200", "1680", "1800"]]]
      .flatMap(([k, title, all]) => kr({ type: "choice", key: "sleep." + k, title, value: x.vals["sleep." + k], options: all.map(t => [t, String(t / 60)]), words: minutes }));
    const deep = [...new Set([...(d.id === "inkeys60" ? ROWS60 : ROWS).flat().map(q => depthOf(val(d, "depth").now)(q.id))])].sort(), nMap = Object.keys(parse(val(d, "map").now, "~")).length, foot = isOld(d) ? `Values from 14:29. ${offNote(d)}` : `Every setting shows what the ${w} last confirmed.${fv("in.untried", "") ? ` As far as we know, nobody has tried these changes on this model yet: DPI stages, sleep. A change counts only when the ${w} confirms it.` : ""}${fv("in.first", "") ? " These are the settings of the first profile. This mouse does not tell which profile is in use, so if another one is, nothing changes until you switch back." : ""}${x.helper ? " " + (X(d).words || ATK).through : ""}`;
    const more = (go, icon, title, sub) => row({ icon, color: d.tone, title, sub, link: true, go: "sub:" + go });
    const light = x.office || !Object.keys(x.zones).length ? "" : fgrp("Lighting", lightRows(d, c));
    const prof = w === "mouse" && x.profiles ? fgrp("Profile", profileRows(d, c), fv("in.oneprofile", "") ? "" : "The button under the mouse changes it too.") : "";
    if (fv("in.profread", "")) return out(`${prof}<div class="group-title">Settings of profile ${val(d, "profile").now}</div><div class="group" aria-busy="true">${[150, 110, 170, 130, 90].map(n => `<div class="row noicon"><span class="row-main">${sk(n, 12, 6)}</span>${sk(70, 12, 6)}</div>`).join("")}${vh("Settings: not read yet")}</div><p class="footnote">Reading…</p>`);
    if (x.logi) {
      /* A mouse without profiles of its own uses its factory's: nothing can be stored, so the computer can decide instead. */
      const blank = fv("in.blank", ""), off = val(d, "onboard").now === "off", why = "The mouse has no stored profiles of its own yet and uses the ones of its factory, which can't be changed. Save a profile once with the maker's program.";
      const mode = kr({ type: "switch", key: "onboard", title: "Onboard profiles", value: x.vals.onboard, sub: off ? "Off: what is chosen here counts, until the mouse is switched off. The buttons of the mouse that change its DPI or profile do nothing meanwhile. Switch this on to go back."
        : "The mouse uses the profile of its factory. Switch this off to change the DPI and the polling rate here. Until the mouse is switched off, its buttons for DPI and profile then do nothing." });
      const rate = poll({ options: (x.rates || ["125", "250", "500", "1000"]).map(v => [v, v]) }), only = (title, value) => [fr(title, why, `<span class="row-value">${value}</span>`)];
      const end = blank ? foot.replace("DPI stages, sleep", "onboard profiles") : foot.replace("these changes on this model yet: DPI stages, sleep", "these changes on this model yet: polling rate");
      if (blank) return out(`${fgrp("Profile", mode)}${fgrp("DPI", off ? dpiRows(d, c) : only("DPI now", "1600"))}${fgrp("Connection", off ? rate : only("Polling rate", "1000 a second"))}<p class="footnote">${end}</p>`);
      return out(`${fgrp("Profile", profileRows(d, c), "A button of the mouse can change it too.")}${fgrp("DPI", [...dpiRows(d, c), ...stagesRows(d, c), ...POP.dpiRows(d, x, kr, stages(val(d, "stages").now).list), ...POP.lodRows(d, x, kr)])}
        ${fgrp("Buttons", [more("in-map", I.hand, "What each button does", nMap ? `${nMap} changed` : "Nothing is changed here")])}${light}${fgrp("Connection", rate)}<p class="footnote">${end}</p>`);
    }
    if (x.office) return out(OFFICE.page(d, x, { kr, dpiRows: x.dpi && dpiRows(d, c), foot: isOld(d) ? foot : `Every setting shows what the ${w} last confirmed. As far as we know, nobody has tried these changes on this model yet. A change counts only when the ${w} confirms it.` }));
    if (w === "mouse") return out(`${prof}${fgrp("DPI", [...x.noNow ? [] : dpiRows(d, c), ...stagesRows(d, c), ...ATK.colourRows(d, x, c, { val, fto, status, stages, swatch: SWATCH })], fv("in.forgets", "") ? "A change of the DPI can be lost when this mouse is switched off." : "")}
      ${fgrp("Buttons", [more("in-map", I.hand, "What each button does", nMap ? `${nMap} changed` : "Nothing is changed here"), ...(x.debounced ? kr({ type: "slider", key: "debounce", title: "Debounce", sub: "How long a button must be quiet before it counts again. Too short, and one press can click twice.", value: x.vals.debounce, min: 1, max: 10, words: v => `${v} ms` }) : [])])}
      ${UNB.movement(x, kr, fgrp)}${UNB.wheel(x, kr, fgrp)}${!x.vals.wheel ? "" : fgrp("Wheel", [...kr({ type: "choice", key: "wheel", title: "How the wheel turns", value: x.vals.wheel, options: [["steps", "In steps"], ["free", "Freely"]] }),
        ...kr({ type: "switch", key: "reel", title: "Smart reel", sub: "A fast turn frees the wheel until it stops", value: x.vals.reel }),
        ...kr({ type: "switch", key: "accel", title: "Acceleration", sub: "A fast turn scrolls further", value: x.vals.accel, ...(ro ? { readOnly: "Nobody has confirmed on a real Basilisk V3 Pro that a change is kept, so it can't be changed here." } : {}) })])}
      ${light}${fgrp("Connection and power", [...poll(), ...sleep, ...UNB.lamps(x, kr)], fv("in.forgets", "") ? "A change here can be lost when it is switched off." : "")}<p class="footnote">${foot}</p>`);
    if (x.layers && x.zones.below) return out(`${fgrp("Keys", [more("in-map", I.hand, "What each key does", "Nothing is changed here")])}${light}<p class="footnote">${foot.replace("DPI stages, sleep", "brightness of the light below the keys, light below the keys")}</p>`);
    if (x.pairs) return out(`${fgrp("Keys", [more("in-map", I.hand, "What each key does", "Nothing is changed here"), more("in-more", I.hand, "Second jobs", "No key has one")])}<p class="footnote">${foot}${isOld(d) ? "" : " As far as we know, nobody has tried to change this on this model yet. A change counts only when the keyboard confirms it."}</p>`);
    if (!x.vals.map) return out(`${light}${fgrp("Power", sleep)}<p class="footnote">${foot}</p>`);
    return out(`${fgrp("Profile", kr({ type: "choice", key: "profile", title: "Profile in use", sub: "The keyboard keeps its keys and lights per profile. This page shows the one in use.", value: x.vals.profile, options: [["0", "1"], ["1", "2"], ["2", "3"], ["3", "4"]], words: p => `profile ${+p + 1}` }))}
      ${fgrp("Keys", [more("in-map", I.hand, "What each key does", nMap ? `${nMap} changed` : "Nothing is changed here"), more("in-depth", ICO.depth, "How deep each key must go", `${deep.length > 1 ? `${deep[0]} to ` : ""}${deep.at(-1)} mm`),
        ...kr({ type: "slider", key: "debounce", title: "Debounce", sub: "How long a key must be quiet before it counts again. Too short, and one press can type twice.", value: x.vals.debounce, min: 0, max: 30, words: v => `${v} ms` }),
        ...kr({ type: "switch", key: "swap", title: "Swap W A S D and the arrow keys", sub: "Each does what the other did", value: x.vals.swap })])}
      ${light}${fgrp("Sleep", timers, "In minutes without use.")}${fgrp("Connection", [...poll({ readOnly: "The keyboard stores this value but is not known to follow it, so it can't be changed here." })])}<p class="footnote">${foot}</p>`);
  };
  const bar = d => `<button class="back" data-go="home">${I.back}Home</button><button class="back in-up" data-go="dev:${d.id}" title="${d.name}">${I.back}<span>${d.name}</span></button><span class="main-title">${S.sub.startsWith("in-depth") ? "Key depth" : S.sub === "in-more" ? "Second jobs" : S.sub === "in-colours" ? "Colours" : S.sub === "in-access" ? "Access" : X(d).kind === "mouse" ? "Buttons" : "Keys"}</span>`;
  const sub = d => S.sub === "in-access" ? ACC.page(d) : S.sub === "in-colours" ? KCO.page(d, { ui, board, rowsOf, partsOf, banner, isOld, offNote, ICO }) : S.sub === "in-depth" ? deepPage(d) : S.sub === "in-more" ? MAG.more(d, { ctx, ui, board, rowsOf, partsOf, banner, isOld, offNote, ICO }) : keysPage(d);
  const dialog = d => { const key = "map", v = val(d, key), deep = X(d).deep, n = new Set([...Object.keys(parse(v.now, "~")), ...(deep ? Object.keys(parse(val(d, "depth").now, ",")) : [])]).size, t = thing(d), what = d.id === "inq1he" ? "Each key gets back its original settings, including which ones follow the profile. The profile default stays as it is." : `Every ${t} does again what it did${deep ? ", and goes as deep as it did," : ""} before the first change made here.`;
    if (beside(d)) return `<div class="scrim"><div class="dialog" role="dialog" aria-label="Put every original back?"><div class="dialog-icon">${I.warn}</div><h2>Put every original back?</h2><p>Every button does again what it did before the first change made here, and ${beside(d)} are as they were then, too. Your changes will be gone.</p>
      <div class="facts"><div><span>Device</span><b>${d.name}</b></div><div><span>Part</span><b>All buttons, the DPI stages and the polling rate, in the profile in use</b></div><div><span>Effect</span><b>${n ? `${n} button${n > 1 ? "s" : ""} and ` : ""}${beside(d)} put back</b></div><div><span>Stays as it is</span><b>Other profiles, lights, settings</b></div></div>
      <div class="dialog-actions"><button class="btn" data-close="1">Cancel</button><button class="btn red" data-close="1" data-fx="${fto(`${d.id}.${key}`, v.now, "-")}">Put back</button></div></div></div>`;
    return `<div class="scrim"><div class="dialog" role="dialog" aria-label="Put every original back?"><div class="dialog-icon">${I.warn}</div><h2>Put every original back?</h2><p>${what} Your ${n} change${n > 1 ? "s" : ""} will be gone.</p>
      <div class="facts"><div><span>Device</span><b>${d.name}</b></div><div><span>Part</span><b>${deep ? "All keys and depths, in this profile" : `All ${t}s, in the profile in use`}</b></div><div><span>Effect</span><b>${n} ${t}${n > 1 ? "s" : ""} put back</b></div><div><span>Stays as it is</span><b>Other profiles, lights, settings</b></div></div>
      <div class="dialog-actions"><button class="btn" data-close="1">Cancel</button><button class="btn red" data-close="1" data-fx="${fto(`${d.id}.${key}`, v.now, "-")}">Put back</button></div></div></div>`; };

  /* ---------- Home and Batteries ---------- */
  const SAY = { poll: ["Polling rate", v => `${v} a second`], dpi: ["DPI now", v => v], sleep: ["Sleep when not used", minutes], profile: ["Profile in use", v => +v + 1], debounce: ["Debounce", v => `${v} ms`], wheel: ["How the wheel turns", v => v === "steps" ? "in steps" : "freely"], reel: ["Smart reel", v => v === "on" ? "On" : "Off"] };
  const alerts = () => ids().map(id => globalThis.INVIEW(id)).filter(d => isLiveish(d)).flatMap(d => { const p = d.parts[0], go = "dev:" + d.id;
    return [...(p && p.pct != null && p.pct <= 15 ? [{ icon: I.battery, title: `${d.name} battery is low (${p.pct}%)`, sub: "Read at 14:32", go }] : []),
      ...Object.keys(SAY).filter(k => X(d).vals && X(d).vals[k] && val(d, k).bad).map(k => ({ icon: I.warn, title: `${d.name} did not confirm a change`, sub: `${SAY[k][0]}: still ${SAY[k][1](val(d, k).now)}`, go }))]; });
  const ids = () => !on() ? [] : (S.f["in.list"] || ["inmouse", "inkeys", "inother"].concat(["inkeysbatt", "inotherbatt", "inwooting", "inapex", "inkeys60", "inq1he", "inhunts60", "inapexpro", "inhuntsv2", "invia", "inlogi", "inironclaw", ...UNB.ids, ...TRY.ids, ...POP.ids, ...ATK.ids, LAY.ID, ...Object.keys(OFFICE.devices)].filter(i => i === S.dev)).join()).split(",");
  /* One without a battery is not on the Batteries page. */
  const battery = () => ids().filter(id => D[id].parts.length || D[id].battLine).map(id => { const d = globalThis.INVIEW(id), x = X(d), st = state(id), p = d.parts[0], gone = d.link === "off";
    return { id, name: d.name, kind: x.kind, usb: true, page: id, fresh: gone ? "gone" : "read", parts: [p && p.pct != null ? { pct: p.pct, ...(gone ? { old: "14:29" } : {}) } : { why: st === "noaccess" ? "no access" : x.noBattery && !gone ? "battery can't be read by cable" : x.none && !p ? "no battery reported" : gone ? "not connected" : "not read yet" }] }; });
  const register = () => { for (const [id, x] of Object.entries(DEVICES)) D[id] = { id, input: true, dongle: true, link: "live", seen: "now", cls: x.kind, tone: x.tone, name: x.name, brand: "", model: `${KIND[x.kind]} · ${x.by === "bluetooth" ? "Bluetooth" : `USB ${x.by}`}`, parts: x.pct == null ? [] : [{ key: "one", label: "Battery", pct: x.pct }], battLine: x.noBattery, about: {} };
    Object.assign(ART, ART_IN); };
  const sc = (dev, f, o) => ({ view: "device", dev, ...o, f: { bat: "bat-inputs", "in.dev": dev, ...f } });
  const M = "inmouse", KB = "inkeys", F6 = "inkeys60", G5 = "inlogi", mp = { sub: "in-map" }, rp = { sub: "in-depth" };
  const scenes = {
    "Mice and keyboards: mouse": {
      "in-lights-two": ["Two colours in turn", sc("inhuntsv2")], "in-lights-stars": ["Stars, with a speed", sc("inhuntsv2", { "inhuntsv2.light.keys": "stars/ff3b30/1" })],
      "in-mouse": ["Basilisk V3 Pro", sc(M)], "in-mouse-reactive": ["Lighting: strip, colour and speed", sc(M, { "in.zone": "strip" })], "in-mouse-colour": ["Lighting: another colour", sc(M, { "in.zone": "strip", "in.colour": "2f6bff" })],
      "in-ironclaw": ["Ironclaw RGB Wireless by cable", sc("inironclaw")],
      "in-ironclaw-wait": ["Ironclaw DPI stage waiting", sc("inironclaw", { "inironclaw.active": "1>2" })],
      "in-ironclaw-unconfirmed": ["Ironclaw brightness not confirmed", sc("inironclaw", { "inironclaw.bri.whole": "60!40" })],
      "in-ironclaw-recovery": ["Ironclaw hardware mode unconfirmed", sc("inironclaw", { "in.ironRecovery": "1" })],
      "in-ironclaw-noaccess": ["Ironclaw settings access unavailable", sc("inironclaw", { "in.state": "noaccess" })],
      "in-mouse-stages": ["Stages: add, change, remove", sc(M, { "in.edit": "400,800,1600,3200,6400@2" })], "in-mouse-axes": ["Two DPI values", sc(M, { [M + ".dpi"]: "1600x800" })],
      "in-mouse-profile": ["Profile 2 in use", sc(M, { [M + ".profile"]: "2", [M + ".dpi"]: "1200", [M + ".stages"]: "800,1200,1600,2400,3200@1" })], "in-mouse-profile-wait": ["Profile waiting", sc(M, { [M + ".profile"]: "1>2" })], "in-mouse-profile-failed": ["Profile not confirmed", sc(M, { [M + ".profile"]: "1!2" })],
      "in-mouse-profile-reading": ["Another profile, its values not read yet", sc(M, { [M + ".profile"]: "2", "in.profread": "1" })], "in-mouse-profile-one": ["Only one profile is set up", sc(M, { "in.oneprofile": "It has only this profile. The maker's app can add more." })], "in-mouse-profile-unsaid": ["It did not say which profiles it has", sc(M, { "in.oneprofile": "It did not say which profiles it has." })],
      "in-mouse-profile-stages": ["Stages of profile 2: always five", sc(M, { [M + ".profile"]: "2", [M + ".dpi"]: "1200", [M + ".stages"]: "800,1200,1600,2400,3200@1", "in.edit": "800,1200,1600,2400,3200@1" })],
      "in-mouse-wait": ["Waiting for the mouse to confirm", sc(M, { [M + ".stages"]: "400,800,1600,3200@2>400,800,1600,3200@3" })], "in-mouse-failed": ["Did not confirm", sc(M, { [M + ".stages"]: "400,800,1600,3200@2!400,800,1600,3200@3" })],
      "in-mouse-poll-wait": ["Polling rate waiting", sc(M, { [M + ".poll"]: "1000>500" })], "in-mouse-poll-failed": ["Polling rate not confirmed", sc(M, { [M + ".poll"]: "1000!500" })],
      "in-mouse-reading": ["Waiting for the first answer", sc(M, { "in.state": "reading" })], "in-mouse-asleep": ["Asleep", sc(M, { "in.state": "asleep" })], "in-mouse-unplugged": ["Receiver unplugged", sc(M, { "in.state": "unplugged" })], "in-mouse-noaccess": ["No permission", sc(M, { "in.state": "noaccess" })],
      "in-mouse-noanswer": ["No answer", sc(M, { "in.state": "noanswer" })], "in-mouse-error": ["The system reports an error", sc(M, { "in.state": "failed" })], "in-mouse-readonly": ["Some settings cannot be changed here", sc(M, { "in.ro": "light" })],
      "in-mouse-untried": ["Some changes nobody has tried on this model", sc(M, { "in.untried": "1" })],
      "in-mouse-forgets": ["A mouse that can forget a change", sc(M, { "in.forgets": "1" })] },
    "Mice and keyboards: a Logitech mouse": {
      "in-logi": ["G502 X LIGHTSPEED: changed in its stored profile", sc(G5, { "in.untried": "1" })], "in-logi-blank": ["No profiles of its own: only read", sc(G5, { "in.blank": "1", "in.untried": "1" })],
      "in-logi-off": ["No profiles of its own: the computer decides", sc(G5, { "in.blank": "1", "in.untried": "1", [G5 + ".onboard"]: "off" })], "in-logi-buttons": ["Its buttons", sc(G5, { "in.beside": "1" }, mp)],
      "in-logi-main": ["A main button stays as it is", sc(G5, { "in.key": "left" }, mp)], "in-logi-reset": ["Put every original back, DPI and rate too", sc(G5, { "in.beside": "1" }, { ...mp, dialog: "in-map" })] },
    ...OFFICE.scenes(sc),
    ...LAY.scenes(sc),
    "Mice and keyboards: keyboard": {
      "in-keyboard": ["By cable, battery not readable", sc(KB)], "in-keyboard-battery": ["By receiver, with a battery", sc("inkeysbatt")], "in-keyboard-wait": ["Profile waiting", sc(KB, { [KB + ".profile"]: "0>1" })], "in-keyboard-failed": ["Light not confirmed", sc(KB, { [KB + ".light.keys"]: "breathing/ff9500/2!wave/ff9500/2" })],
      "in-keyboard-effect": ["An effect without a name", sc(KB, { [KB + ".light.keys"]: "other/ff9500/2" })], "in-keyboard-unplugged": ["Unplugged", sc(KB, { "in.state": "unplugged" })], "in-keyboard-noaccess": ["No permission", sc(KB, { "in.state": "noaccess" })] },
    "Mice and keyboards: what a key does": {
      "in-keys": ["Keys", sc(F6, {}, mp)], "in-keys-letters": ["Keys: letters", sc(F6, { "in.key": "g", "in.cat": "letters" }, mp)], "in-keys-wait": ["Key waiting", sc(F6, { [F6 + ".map"]: "caps=Left Ctrl~rctrl=Mute>caps=Escape~rctrl=Mute" }, mp)], "in-keys-failed": ["Key not confirmed", sc(F6, { [F6 + ".map"]: "caps=Left Ctrl~rctrl=Mute!rctrl=Mute" }, mp)], "in-mouse-first-profile": ["Settings of the first profile only", sc(M, { "in.first": "1" })], "in-buttons-unstored": ["A button that works and was not stored", sc(M, { "in.unstored": "1" }, mp)], "in-settings-first": ["One block of settings, before the first change", sc("inaula", { "in.kept": "first" })], "in-settings-kept": ["Old settings kept, to put back", sc("inaula", { "in.kept": "back" })], "in-settings-cut": ["Writing the settings was cut off", sc("inaula", { "in.kept": "cut" })], "in-settings-cut-unknown": ["Cut off, and it holds something else", sc("inaula", { "in.kept": "unknown" })], "in-settings-damaged": ["The saved copy cannot be read", sc("inaula", { "in.kept": "damaged" })], "in-settings-others": ["Other settings changed too", sc("inaula", { "in.kept": "others" })],
      "in-keys-reset": ["Put every original back", sc(F6, {}, { ...mp, dialog: "in-map" })], "in-keys-profile": ["A keyboard whose profile in use can be changed", sc(F6, { "in.profile": "2" }, mp)], "in-keys-unplugged": ["Keys: unplugged", sc(F6, { "in.state": "unplugged" }, mp)], "in-keys-none": ["Nothing changed yet", sc(F6, { [F6 + ".map"]: "-" }, mp)], "in-keys-fn": ["Fn stays Fn", sc(F6, { "in.key": "fn" }, mp)], "in-keys-fixed": ["A keyboard whose keys can't be changed", sc(F6, { "in.fixed": "1", [F6 + ".map"]: "-" }, mp)],
      "in-keys-reading": ["Keys not read yet", sc(F6, { "in.keys": "reading" }, mp)], "in-keys-error": ["Keys not readable", sc(F6, { "in.keys": "error" }, mp)],
      "in-keys-older": ["An older copy: which one is the original?", sc(F6, { "in.older": "1", [F6 + ".map"]: "-", [F6 + ".depth"]: "-" }, mp)], "in-keys-older-two": ["Two older copies", sc(F6, { "in.older": "2", [F6 + ".map"]: "-", [F6 + ".depth"]: "-" }, mp)], "in-keys-layers": ["Several layers, places not known", sc("invia", {}, mp)],
      "in-buttons": ["Mouse buttons", sc(M, {}, mp)], "in-buttons-left": ["A button that stays as it is", sc(M, { "in.key": "left" }, mp)], "in-buttons-macro": ["A button that plays a macro", sc(M, { "in.key": "front", [M + ".map"]: "front=Plays a macro" }, mp)],
      "in-buttons-untried": ["A model whose buttons nobody has tried to change", sc(M, { "in.untried": "1" }, mp)],
      "in-buttons-forgets": ["A mouse that can forget its buttons", sc(M, { "in.forgets": "1" }, mp)] },
    ...KCO.scenes(sc, F6),
    "Mice and keyboards: key depth": {
      "in-depth-profile": ["Q1 HE 8K, one override", sc("inq1he", {}, rp)],
      "in-depth-profile-default": ["Q1 HE 8K, inherited depth", sc("inq1he", { "in.key": "e" }, rp)],
      "in-depth-profile-several": ["Q1 HE 8K, several keys", sc("inq1he", { "in.sel": "w,a,s,d" }, rp)],
      "in-depth": ["Depth of one key", sc(F6, {}, rp)], "in-depth-wait": ["Waiting", sc(F6, { [F6 + ".depth"]: "w=0.4,a=0.4,s=0.4,d=0.4>w=0.8,a=0.4,s=0.4,d=0.4" }, rp)], "in-depth-rapid-wait": ["Rapid trigger waiting", sc(F6, { "in.key": "enter", [F6 + ".rapid"]: "w,a,s,d>w,a,s,d,enter" }, rp)],
      "in-depth-rapid-failed": ["Rapid trigger not confirmed", sc(F6, { "in.key": "enter", [F6 + ".rapid"]: "w,a,s,d!w,a,s,d,enter" }, rp)],
      "in-depth-rapid-zero": ["Rapid trigger: the keyboard says 0 for both distances", sc(F6, { "in.key": "enter", "in.moves": "0" }, rp)], "in-depth-rapid-zero-wait": ["Both distances waiting", sc(F6, { "in.key": "enter", "in.moves": "0", "in.moveswait": "1" }, rp)],
      "in-depth-rapid-odd": ["Rapid trigger: a distance nobody knows", sc(F6, { "in.key": "enter", "in.moves": "2.55" }, rp)], "in-depth-rapid-set": ["Rapid trigger on, with distances that were set", sc(F6, { "in.key": "enter", "in.moves": "0.2", [F6 + ".rapid"]: "w,a,s,d,enter" }, rp)],
      "in-depth-ends": ["The dead zone at the bottom", sc(F6, { "in.key": "e", "in.ends": "1" }, rp)], "in-depth-ends-top": ["The dead zone at the top, opened with Try it", sc(F6, { "in.key": "e", "in.ends": "1", "in.rel": "2.8", "in.top": "0.2" }, rp)], "in-depth-ends-open": ["Letting go, opened with Try it", sc(F6, { "in.key": "e", "in.ends": "1", "in.rel": "2.8" }, rp)],
      "in-depth-ends-wait": ["Letting go: waiting", sc(F6, { "in.key": "e", "in.ends": "1", "in.rel": "2.8", "in.endwait": "rel:1.5" }, rp)], "in-depth-ends-failed": ["Dead zone: not confirmed", sc(F6, { "in.key": "e", "in.ends": "1", "in.endbad": "bottom:0.5" }, rp)],
      "in-depth-rapid-on": ["Rapid trigger on, the original is off", sc(F6, { "in.key": "enter", [F6 + ".rapid"]: "w,a,s,d,enter" }, rp)],
      "in-depth-failed": ["Not confirmed", sc(F6, { [F6 + ".depth"]: "w=0.4,a=0.4,s=0.4,d=0.4!w=0.8,a=0.4,s=0.4,d=0.4" }, rp)],
      "in-depth-shallow": ["A light touch", sc(F6, { [F6 + ".depth"]: "w=0.2" }, rp)], "in-depth-unplugged": ["Depth: unplugged", sc(F6, { "in.state": "unplugged" }, rp)], "in-depth-reset": ["Put every original back", sc(F6, {}, { ...rp, dialog: "in-map" })],
      "in-depth-read": ["Only read", sc(KB, {}, rp)] },
    "Mice and keyboards: where they are": {
      "in-keys-only": ["Only its keys are known", sc("inapex", { "in.forgets": "1" })], "in-keys-untried-media": ["Its keys: Off and media keys nobody has tried", sc("inapex", { "in.forgets": "1" }, mp)], "in-keys-other-profile": ["Its keys may be of another profile: nothing is changed", sc("inapex", { "in.forgets": "1", "in.other": "1" }, mp)], "in-other": ["Cannot be controlled yet", sc("inother")], "in-other-battery": ["Cannot be controlled yet, battery read", sc("inotherbatt")], "in-home": ["Home", sc(null, {}, { view: "home" })],
      "in-home-attention": ["Notifications: battery low, change not confirmed", sc(M, { "in.pct": "9", [M + ".poll"]: "1000!500" }, { view: "home", notices: true })], "in-home-asleep": ["Home: mouse asleep", sc(M, { "in.state": "asleep" }, { view: "home" })],
      "in-batteries": ["Batteries", sc(null, {}, { view: "batteries" })], "in-batteries-asleep": ["Batteries: mouse asleep", sc(M, { "in.state": "asleep" }, { view: "batteries" })] }
  };
  Object.assign(scenes, UNB.scenes(sc), MAG.scenes(sc, F6), ACC.scenes(sc));
  scenes["Mice and keyboards: keyboard screen"] = Object.fromEntries(
    ["empty", "loading", "ready", "failed", "sending", "sent", "clearing", "cleared", "error"].map(state =>
      ["in-screen-" + state, ["Keyboard screen · " + state, sc(state === "ready" ? "inapexpro" : "inapex", { "in.screen": state })]]));
  Object.assign(scenes, POP.scenes(sc));
  Object.assign(scenes, ATK.scenes(sc));
  return { on, ids, view, fresh, page, bar, sub, dialog, alerts, battery, register, scenes, kit: () => ({ board, rowsOf, partsOf }) };
})();
