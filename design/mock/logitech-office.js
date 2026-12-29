/* Logitech mice and keyboards of offices, by Bluetooth or with a receiver (approved 2026-12-24 by the coordinator, under the owner's delegation).
   Loaded before inputs.js, which draws them with the parts of every mouse and keyboard; nothing here looks new. A row is drawn only for a
   setting the device says it has. The words are those of crates/dc-app/src/view/input/{rows,page}.rs. */
globalThis.OFFICE = (() => {
  /* 2 to 49, and at the end of the slider "never", which the device has as 255. */
  const speed = v => +v === 50 ? "Never" : `${v} quarter turns a second`;
  const devices = {
    inmaster: { name: "Logitech MX Master 3S", kind: "mouse", by: "bluetooth", tone: "#5b8def", pct: 60, office: true, dpi: { min: 200, max: 8000, step: 50, stages: 1 },
      zones: {}, effects: [], speeds: 0, vals: { dpi: "1000", wheel: "steps", release: "16", scroll: "off", thumb: "off" } },
    inergo: { name: "Logitech MX Ergo", kind: "mouse", by: "receiver", tone: "#8f6be8", pct: 45, office: true, zones: {}, effects: [], speeds: 0, vals: { pointer: "105" } },
    inmxkeys: { name: "Logitech MX Keys S", kind: "keyboard", by: "bluetooth", tone: "#3a9fd0", pct: 75, office: true, zones: {}, effects: [], speeds: 0, vals: { fn: "off" } },
    /* The three rows of 2026-12-25: how strongly the wheel holds, the light of the keys as a whole, and performance mode. */
    inforce: { name: "Logitech MX Anywhere 3", kind: "mouse", by: "receiver", tone: "#5b8def", pct: 60, office: true, dpi: { min: 200, max: 4000, step: 50, stages: 1 },
      zones: {}, effects: [], speeds: 0, vals: { dpi: "1000", wheel: "steps", release: "16", force: "50", scroll: "off" } },
    inlit: { name: "Logitech MX Keys", kind: "keyboard", by: "receiver", tone: "#3a9fd0", pct: 75, office: true, zones: {}, effects: [], speeds: 0, vals: { fn: "off", lit: "on" } },
    inperf: { name: "Logitech G305", kind: "mouse", by: "receiver", tone: "#5b8def", pct: 82, office: true, dpi: { min: 200, max: 12000, step: 50, stages: 1 },
      zones: {}, effects: [], speeds: 0, vals: { dpi: "800", poll: "1000", perf: "on" } },
    /* The rows of 2026-12-28: keys that are switched off, the system the keys are for, how long the light stays on, and how strongly a mouse shakes. */
    inoffkeys: { name: "Logitech MX Keys S", kind: "keyboard", by: "receiver", tone: "#3a9fd0", pct: 75, office: true, zones: {}, effects: [], speeds: 0,
      vals: { fn: "off", system: "Windows", caps: "off", insert: "on", win: "off", away: "15", near: "30", cable: "300" } },
    inshakes: { name: "Logitech MX Master 4", kind: "mouse", by: "receiver", tone: "#5b8def", pct: 60, office: true, dpi: { min: 200, max: 8000, step: 50, stages: 1 },
      zones: {}, effects: [], speeds: 0, vals: { dpi: "1000", shakes: "60" } }
  };
  const time = s => +s % 60 ? `${s} seconds` : +s === 60 ? "1 minute" : s >= 7200 && s % 3600 === 0 ? `${s / 3600} hours` : `${s / 60} minutes`;
  const TIMES = ["5", "10", "15", "30", "60", "180", "300", "600", "1800", "7200"].map(t => [t, time(t)]);
  const page = (d, x, { kr, dpiRows, foot }) => {
    const v = x.vals, taken = fv("in.taken", "") ? { readOnly: "Another program has taken this wheel over, so its direction can only be read here." } : {};
    const wheel = !v.wheel ? [] : [
      ...kr({ type: "choice", key: "wheel", title: "How the wheel turns", value: v.wheel, options: [["steps", "In steps"], ["free", "Freely"]] }),
      ...kr({ type: "slider", key: "release", title: "A fast turn frees the wheel", sub: "How fast it must be. The wheel then turns freely until it stops.", value: v.release, min: 2, max: 50, words: speed }),
      ...(v.force ? kr({ type: "slider", key: "force", title: "Wheel force", sub: "How strongly the wheel holds between its steps", value: v.force, min: 1, max: 100, words: p => p + "%" }) : []),
      ...kr({ type: "switch", key: "scroll", title: "Scroll the other way", sub: "A page moves the other way when the wheel turns. Your system can have a setting for it, too.", value: v.scroll, ...taken }),
      ...(!v.thumb ? [] : kr({ type: "switch", key: "thumb", title: "Thumb wheel the other way", sub: "The same for the wheel at the thumb", value: v.thumb, ...taken }))];
    const lit = !v.lit ? "" : fgrp("Lighting", kr({ type: "switch", key: "lit", title: "Light of the keys", sub: "Off: the keys stay dark, and the light keys of the keyboard do nothing.", value: v.lit }));
    const off = (key, name) => kr({ type: "switch", key, title: `Switch off ${name}`, sub: "On: the key does nothing.", value: v[key] });
    const lasts = (key, title, sub) => kr({ type: "choice", key, title, sub, value: v[key], options: TIMES, words: time });
    const keys = !v.fn ? "" : fgrp("Keys", [
      ...kr({ type: "switch", key: "fn", title: "F1 to F12 without Fn", sub: "Off: these keys do what is printed beside F1 to F12, and Fn makes them F1 to F12. On: the other way round.", value: v.fn }),
      ...(!v.system ? [] : [
        ...kr({ type: "choice", key: "system", title: "The keys are for", sub: "Some keys do something else on each system. Choose the one of this computer.", value: v.system, options: ["Windows", "macOS, iOS", "Linux, Android"].map(o => [o, o]) }),
        ...off("caps", "Caps Lock"), ...off("insert", "Insert"), ...off("win", "the Windows key")])],
      v.system ? "A change here can be lost when it is switched off." : "");
    const times = !v.away ? "" : fgrp("Lighting", [
      ...lasts("away", "Light stays on, hands away", "Counts from the last key you press"),
      ...lasts("near", "Light stays on, hands near", "Counts from the last key you press"),
      ...lasts("cable", "Light stays on, on the cable", "Counts from the last key, while it charges")]);
    const shakes = !v.shakes ? "" : fgrp("Buttons", kr({ type: "choice", key: "shakes", title: "Vibration", sub: "How strongly the mouse shakes when it tells you something.", value: v.shakes,
      options: [["0", "Off"], ["25", "Subtle"], ["45", "Low"], ["60", "Medium"], ["100", "High"]] }));
    const power = !v.perf ? "" : fgrp("Connection and power", [
      ...kr({ type: "choice", key: "poll", title: "Polling rate", sub: "How often the mouse reports to the computer, in times a second", value: v.poll, options: ["125", "250", "500", "1000"].map(r => [r, r]), words: r => `${r} a second` }),
      ...kr({ type: "switch", key: "perf", title: "Performance mode", sub: "Reacts as fast as it can and uses more battery. Off saves the battery.", value: v.perf })]);
    return `${v.pointer ? fgrp("Pointer", kr({ type: "slider", key: "pointer", title: "Pointer speed", sub: "How far the pointer goes when your hand moves. 100% is the usual speed.", value: v.pointer, min: 20, max: 195, words: p => p + "%" })) : ""}
      ${x.dpi ? fgrp("DPI", dpiRows) : ""}
      ${keys}${shakes}
      ${UNB.keyLight(v, kr)}${lit}${times}${power}${wheel.length ? fgrp("Wheel", wheel, fv("in.taken", "") ? "" : "A change here can be lost when it is switched off.") : ""}<p class="footnote">${foot}</p>`;
  };
  const scenes = sc => ({ "Mice and keyboards: Logitech for the office": {
    "in-office": ["MX Master 3S by Bluetooth", sc("inmaster")], "in-office-never": ["No turn frees the wheel", sc("inmaster", { "inmaster.release": "50" })],
    "in-office-wait": ["The wheel waits", sc("inmaster", { "inmaster.release": "16>30" })], "in-office-failed": ["The wheel did not confirm", sc("inmaster", { "inmaster.release": "16!30" })],
    "in-office-taken": ["Another program has the wheels", sc("inmaster", { "in.taken": "1" })], "in-office-gone": ["Not connected", sc("inmaster", { "in.state": "unplugged" })],
    "in-office-ergo": ["MX Ergo: a pointer speed in place of DPI", sc("inergo")], "in-office-keys": ["MX Keys S by Bluetooth", sc("inmxkeys")],
    "in-office-force": ["MX Anywhere 3: how strongly the wheel holds", sc("inforce")], "in-office-force-wait": ["Wheel force waiting", sc("inforce", { "inforce.force": "50>75" })], "in-office-force-failed": ["Wheel force not confirmed", sc("inforce", { "inforce.force": "50!75" })],
    "in-office-lit": ["MX Keys: the light on and off", sc("inlit")], "in-office-lit-wait": ["The light waits", sc("inlit", { "inlit.lit": "on>off" })], "in-office-lit-failed": ["The light did not confirm", sc("inlit", { "inlit.lit": "on!off" })],
    "in-office-perf": ["G305: performance mode", sc("inperf")], "in-office-perf-wait": ["Performance mode waiting", sc("inperf", { "inperf.perf": "on>off" })], "in-office-perf-failed": ["Performance mode not confirmed", sc("inperf", { "inperf.perf": "on!off" })],
    "in-office-off": ["Keys switched off, the system, and how long the light stays on", sc("inoffkeys")], "in-office-off-wait": ["Caps Lock waits", sc("inoffkeys", { "inoffkeys.caps": "off>on" })], "in-office-off-failed": ["A time did not confirm", sc("inoffkeys", { "inoffkeys.near": "30!600" })],
    "in-office-shakes": ["MX Master 4: how strongly it shakes", sc("inshakes")] } });
  return { devices, page, scenes };
})();
