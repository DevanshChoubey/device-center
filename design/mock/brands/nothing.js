/* Nothing and CMF: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. What each model has, and why a row cannot be changed, is dc-api's
   (crates/dc-api/src/nothing.rs; the reasons are in crates/dc-protocol/src/nothing/guard/lists.rs). */
{
  const LEVEL = { low: "Low", mid: "Mid", high: "High" };
  const BASIC = [["balanced", "Balanced"], ["voice", "Voice"], ["treble", "More treble"], ["morebass", "More bass"], ["custom", "Custom"]];
  const CMF = [["dirac", "Dirac"], ["rock", "Rock"], ["electronic", "Electronic"], ["pop", "Pop"], ["vocals", "Enhance vocals"], ["classical", "Classical"], ["custom", "Custom"]];
  const off = (what, why) => `${what} is turned off for this model until it is checked on a real device: ${why}.`;
  const only = what => `${what} can only be read on this model until it is checked on a real device: the sources we have disagree on its command.`;
  const EQ_RO = only("The equalizer"), LAT_RO = only("Low latency mode");
  const RESTARTS = "Changing multipoint restarts this device, so it can only be read here.";
  const dash = (title, sub) => ({ type: "value", title, value: null, sub });
  const sw = (key, title, value, sub, readOnly) => ({ type: "switch", key, title, value, sub, readOnly });
  const parts = [{ key: "l", label: "Left", pct: 71 }, { key: "r", label: "Right", pct: 65 }, { key: "c", label: "Case", pct: 40 }];

  /* The strip and, while noise cancelling is on, its level. */
  const noise = (f, value = "nc") => {
    const level = f("level") || "high";
    return [
      { type: "modes", key: "nc", title: "Noise control", value, words: v => ({ off: "Off", transparency: "Transparency", nc: `Noise cancelling, ${level}`, adaptive: "Adaptive" })[v],
        options: [["off", "off", "Off"], ["transparency", "transparency", "Transparency"], ["nc", "nc", "Noise Cancelling"], ["adaptive", "adaptive", "Adaptive"]] },
      (f("nc") || value) === "nc" && { type: "choice", key: "level", title: "Noise cancelling level", value: "high", options: Object.entries(LEVEL) }
    ];
  };
  const eq = (value, options, readOnly) => ({ type: "choice", key: "eq", title: "EQ preset", value, options, readOnly, words: v => v === "advanced" ? "Advanced" : (options.find(o => o[0] === v) || [])[1] });
  const bass = f => [
    sw("bass", "Enhanced bass", "on"),
    { type: "slider", key: "basslevel", title: "Bass level", value: 3, min: 1, max: 5, step: 1, words: String, locked: (f("bass") || "on") === "on" ? "" : "Turn on Enhanced bass to change the level." }
  ];
  const wear = sw("wear", "In-ear detection", "on", "The earbuds pause music when one comes out");
  const latency = readOnly => sw("latency", "Low latency", "off", "Less audio delay, for games", readOnly);
  const multi = (f, readOnly, word = "earbuds") => sw("multi", "Multipoint", "on", (f("multi") || "on") === "on" ? "Turning it off disconnects the other device." : `The ${word} keep one connection at a time.`, readOnly);

  KIT.brand({
    group: "Nothing and CMF settings",
    devices: [
      { id: "ntear", name: "Pocket Buds", model: "Nothing Ear", brand: "", cls: "earbuds", parts, about: { firmware: "2.0.9.98" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [...noise(f), dash("Personalised noise cancelling", off("Personalised noise cancelling", "the sources we have disagree on whether it has it"))] },
          { title: "Sound", rows: [eq("balanced", BASIC.filter(o => o[0] !== "voice" && o[0] !== "morebass")),
            { type: "reason", text: "Voice and More bass are turned off for this model until they are checked on a real device." }, ...bass(f)] },
          { title: "Controls", rows: [wear, latency(), multi(f)] }] }) },
      { id: "ntear2", name: "Desk Buds", model: "Ear (2)", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "1.0.1.101" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [...noise(f, "adaptive"), sw("personal", "Personalised noise cancelling", "on")] },
          { title: "Sound", rows: [eq("voice", BASIC)] },
          { title: "Controls", rows: [wear, latency(), multi(f, RESTARTS)] }] }) },
      { id: "nthead", name: "Train Cans", model: "Nothing Headphone (1)", brand: "", cls: "headphones", parts: [{ key: "s", label: "Battery", pct: 83 }], about: { firmware: "1.0.1.52" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: noise(f, "transparency") },
          { title: "Sound", rows: [eq("balanced", BASIC, EQ_RO), ...bass(f)] },
          { title: "Controls", rows: [sw("wear", "In-ear detection", "on"), latency(LAT_RO), multi(f, undefined, "headphones")] }] }) },
      { id: "ntcmf", name: "Gym Buds 2a", model: "CMF Buds 2a", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "1.0.0.21" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [dash("Noise control", off("Noise control", "the sources we have disagree on its commands"))] },
          { title: "Sound", rows: [eq("pop", CMF), ...bass(f)] },
          { title: "Controls", rows: [latency(LAT_RO), multi(f)] }] }) }
    ],
    scenes: {
      "nothing": ["Nothing Ear", { dev: "ntear" }],
      "nothing-nc-wait": ["Mode waiting", { dev: "ntear", f: { nc: "transparency>nc" } }],
      "nothing-nc-failed": ["Mode not confirmed", { dev: "ntear", f: { nc: "transparency!nc" } }],
      "nothing-level-wait": ["Level waiting", { dev: "ntear", f: { level: "high>low" } }],
      "nothing-eq-wait": ["Preset waiting", { dev: "ntear", f: { eq: "balanced>treble" } }],
      "nothing-eq-unknown": ["Preset with no settled number", { dev: "ntear", f: { "eq.unrec": "0x03" } }],
      "nothing-eq-advanced": ["Advanced, set by the device", { dev: "ntear", f: { eq: "advanced" } }],
      "nothing-bass-off": ["Enhanced bass off", { dev: "ntear", f: { bass: "off" } }],
      "nothing-bass-wait": ["Bass level waiting", { dev: "ntear", f: { basslevel: "3>5" } }],
      "nothing-switch-wait": ["Switch waiting", { dev: "ntear", f: { latency: "off>on" } }],
      "nothing-switch-failed": ["Switch not confirmed", { dev: "ntear", f: { multi: "on!off" } }],
      "nothing-single": ["Multipoint off", { dev: "ntear", f: { multi: "off" } }],
      "nothing-reading": ["Being read", { dev: "ntear", f: { "kit.state": "reading" } }],
      "nothing-noanswer": ["No answer", { dev: "ntear", f: { "kit.state": "noanswer" } }],
      "nothing-busy": ["Channel in use", { dev: "ntear", f: { "kit.state": "busy" } }],
      "nothing-earlier": ["Values from earlier", { dev: "ntear", f: { "kit.state": "earlier" } }],
      "nothing-lost": ["Link lost", { dev: "ntear", f: { "kit.link": "stale" } }],
      "nothing-ear2": ["Ear (2): multipoint restarts it", { dev: "ntear2" }],
      "nothing-headphone": ["Headphone (1): two settings only read", { dev: "nthead" }],
      "nothing-cmf2a": ["CMF Buds 2a: noise control off", { dev: "ntcmf" }]
    }
  });
}
