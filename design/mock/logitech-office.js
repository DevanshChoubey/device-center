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
    inmxkeys: { name: "Logitech MX Keys S", kind: "keyboard", by: "bluetooth", tone: "#3a9fd0", pct: 75, office: true, zones: {}, effects: [], speeds: 0, vals: { fn: "off" } }
  };
  const page = (d, x, { kr, dpiRows, foot }) => {
    const v = x.vals, taken = fv("in.taken", "") ? { readOnly: "Another program has taken this wheel over, so its direction can only be read here." } : {};
    const wheel = !v.wheel ? [] : [
      ...kr({ type: "choice", key: "wheel", title: "How the wheel turns", value: v.wheel, options: [["steps", "In steps"], ["free", "Freely"]] }),
      ...kr({ type: "slider", key: "release", title: "A fast turn frees the wheel", sub: "How fast it must be. The wheel then turns freely until it stops.", value: v.release, min: 2, max: 50, words: speed }),
      ...kr({ type: "switch", key: "scroll", title: "Scroll the other way", sub: "A page moves the other way when the wheel turns. Your system can have a setting for it, too.", value: v.scroll, ...taken }),
      ...kr({ type: "switch", key: "thumb", title: "Thumb wheel the other way", sub: "The same for the wheel at the thumb", value: v.thumb, ...taken })];
    return `${v.pointer ? fgrp("Pointer", kr({ type: "slider", key: "pointer", title: "Pointer speed", sub: "How far the pointer goes when your hand moves. 100% is the usual speed.", value: v.pointer, min: 20, max: 195, words: p => p + "%" })) : ""}
      ${x.dpi ? fgrp("DPI", dpiRows) : ""}
      ${v.fn ? fgrp("Keys", kr({ type: "switch", key: "fn", title: "F1 to F12 without Fn", sub: "Off: these keys do what is printed beside F1 to F12, and Fn makes them F1 to F12. On: the other way round.", value: v.fn })) : ""}
      ${UNB.keyLight(v, kr)}${wheel.length ? fgrp("Wheel", wheel, fv("in.taken", "") ? "" : "A change here can be lost when it is switched off.") : ""}<p class="footnote">${foot}</p>`;
  };
  const scenes = sc => ({ "Mice and keyboards: Logitech for the office": {
    "in-office": ["MX Master 3S by Bluetooth", sc("inmaster")], "in-office-never": ["No turn frees the wheel", sc("inmaster", { "inmaster.release": "50" })],
    "in-office-wait": ["The wheel waits", sc("inmaster", { "inmaster.release": "16>30" })], "in-office-failed": ["The wheel did not confirm", sc("inmaster", { "inmaster.release": "16!30" })],
    "in-office-taken": ["Another program has the wheels", sc("inmaster", { "in.taken": "1" })], "in-office-gone": ["Not connected", sc("inmaster", { "in.state": "unplugged" })],
    "in-office-ergo": ["MX Ergo: a pointer speed in place of DPI", sc("inergo")], "in-office-keys": ["MX Keys S by Bluetooth", sc("inmxkeys")] } });
  return { devices, page, scenes };
})();
