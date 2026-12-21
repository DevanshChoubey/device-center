/* Google Fast Pair: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. The app's side is crates/dc-app/src/view/brands/fastpair.rs.
   "kit.model" picks what the device reports: worn (default), notworn, some, nomodes, one, bare (no model ID and no battery). */
(() => {
  const MODES = [["off", "off", "Off"], ["transparency", "transparency", "Transparency"], ["adaptive", "adaptive", "Adaptive"], ["nc", "nc", "Noise Cancelling"]];
  const WORDS = { off: "Off", transparency: "Transparency", adaptive: "Adaptive", nc: "Noise cancelling" };
  const NOTHING = "Device Center found no setting it can change on this device.";
  const noise = (m, f) => {
    if (m === "nomodes") return [{ type: "value", title: "Noise control", value: "Not offered", sub: "The device lists no noise control modes" }];
    if (m === "one") return [{ type: "value", title: "Noise control", value: "Off", sub: "The device lists no other mode" }];
    const accepted = m === "some" ? ["off", "transparency"] : MODES.map(o => o[0]), now = f("noise") || "nc";
    const drawn = MODES.filter(o => accepted.includes(o[0]) || o[0] === now), out = MODES.filter(o => !drawn.includes(o));
    return [
      { type: "modes", key: "noise", title: "Noise control", value: "nc", options: drawn, words: v => WORDS[v] || v, locked: m === "notworn" ? "The device does not allow this change right now; it may have to be worn" : "" },
      m === "refused" && { type: "reason", text: "The device refused the change; it may accept it only from its own buttons or a phone" },
      out.length > 0 && { type: "reason", text: `Not accepted right now: ${out.map(o => WORDS[o[0]]).join(", ")}` }];
  };
  const page = silent => (d, f) => {
    const m = fv("kit.model", "worn"), bare = m === "bare";
    return {
      groups: [
        { title: "Noise control", rows: silent ? [{ type: "value", title: "Noise control", value: null, sub: `${d.name} did not answer.` }] : noise(m, f) },
        { title: "Google Fast Pair", rows: [{ type: "value", title: "Model ID", value: bare ? "Not reported" : "0xAABBCC" }, bare && { type: "value", title: "Battery", value: "Not reported" }],
          note: "Device Center reads only what the device shares through Google Fast Pair. The maker's app may have more settings." }],
      readOnly: silent || m === "nomodes" || m === "one" ? NOTHING : ""
    };
  };
  const common = { model: "Fast Pair device", brand: "Fast Pair", navNote: "Settings (Google Fast Pair)" };
  KIT.brand({
    group: "Google Fast Pair settings",
    devices: [
      { ...common, id: "fpbuds", name: "Garden Buds", cls: "earbuds", tone: "#4fb0e8", about: { firmware: "1.2.3" }, page: page(false),
        parts: [{ key: "l", label: "Left", pct: 87 }, { key: "r", label: "Right", pct: 65 }, { key: "c", label: "Case", pct: null }] },
      { ...common, id: "fpcans", name: "Porch Cans", cls: "headphones", tone: "#7aa56b", about: { firmware: "2.0.1" }, page: page(true),
        parts: [{ key: "b", label: "Battery", pct: 82 }] },
      { ...common, id: "fpbare", name: "Quiet Buds", cls: "earbuds", tone: "#4fb0e8", about: {}, page: page(true), parts: [] }],
    scenes: {
      "fastpair": ["Noise control listed", { dev: "fpbuds" }],
      "fastpair-wait": ["Mode waiting", { dev: "fpbuds", f: { noise: "nc>transparency" } }],
      "fastpair-failed": ["Mode not confirmed", { dev: "fpbuds", f: { noise: "nc!transparency" } }],
      "fastpair-refused": ["Refused by the device", { dev: "fpbuds", f: { "kit.model": "refused", noise: "nc!transparency" } }],
      "fastpair-notworn": ["Not worn: no mode accepted", { dev: "fpbuds", f: { "kit.model": "notworn", noise: "off" } }],
      "fastpair-some": ["Only some modes accepted", { dev: "fpbuds", f: { "kit.model": "some", noise: "off" } }],
      "fastpair-unrec": ["Unknown mode", { dev: "fpbuds", f: { "noise.unrec": "0x04" } }],
      "fastpair-one": ["One mode listed", { dev: "fpbuds", f: { "kit.model": "one" } }],
      "fastpair-nomodes": ["No modes listed", { dev: "fpbuds", f: { "kit.model": "nomodes" } }],
      "fastpair-silent": ["No answer about noise control", { dev: "fpcans" }],
      "fastpair-bare": ["Reports almost nothing", { dev: "fpbare", f: { "kit.model": "bare" } }],
      "fastpair-stale": ["Link lost", { dev: "fpbuds", f: { "kit.link": "stale" } }],
      "fastpair-earlier": ["Reconnected, old values", { dev: "fpbuds", f: { "kit.state": "earlier" } }],
      "fastpair-reading": ["Being read", { dev: "fpcans", f: { "kit.state": "reading" } }],
      "fastpair-busy": ["Channel in use", { dev: "fpbuds", f: { "kit.state": "busy" } }]
    }
  });
})();
