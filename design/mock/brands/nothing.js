/* Nothing and CMF: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. What each model has, and why a row cannot be changed, is dc-api's
   (crates/dc-api/src/nothing.rs; the reasons are in crates/dc-protocol/src/nothing/guard/lists.rs). */
{
  const LEVEL = { low: "Low", mid: "Mid", high: "High" };
  const BASIC = [["balanced", "Balanced"], ["voice", "Voice"], ["treble", "More treble"], ["morebass", "More bass"], ["custom", "Custom"]];
  const CMF = [["dirac", "Dirac"], ["rock", "Rock"], ["electronic", "Electronic"], ["pop", "Pop"], ["vocals", "Enhance vocals"], ["classical", "Classical"], ["custom", "Custom"]];
  const OFF = "Not confirmed on this model yet, so Device Center does not show it.", ONLY = "Not confirmed on this model yet, so Device Center only shows it.";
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
  /* A model whose noise cancelling has no levels. */
  const noise3 = { type: "modes", key: "nc", title: "Noise control", value: "nc", words: v => ({ off: "Off", transparency: "Transparency", nc: "Noise cancelling" })[v],
    options: [["off", "off", "Off"], ["transparency", "transparency", "Transparency"], ["nc", "nc", "Noise Cancelling"]] };
  const eq = (value, options, readOnly) => ({ type: "choice", key: "eq", title: "EQ preset", value, options, readOnly, words: v => v === "advanced" ? "Advanced" : (options.find(o => o[0] === v) || [])[1] });
  const bass = f => [
    sw("bass", "Enhanced bass", "on"),
    { type: "slider", key: "basslevel", title: "Bass level", value: 3, min: 1, max: 5, step: 1, words: String, locked: (f("bass") || "on") === "on" ? "" : "Turn on Enhanced bass to change the level." }
  ];
  const wear = sw("wear", "In-ear detection", "on", "The earbuds pause music when one comes out");
  const latency = readOnly => sw("latency", "Low latency", "off", "Less audio delay, for games", readOnly);
  const multi = (f, readOnly, word = "earbuds") => sw("multi", "Multipoint", "on", (f("multi") || "on") === "on" ? "Turning it off disconnects the other device." : `The ${word} keep one connection at a time.`, readOnly);

  /* The custom curve: a slider for each band where it can be changed. */
  const db = v => `${v > 0 ? "+" : ""}${v} dB`;
  const curve = { title: "Custom EQ", note: "You hear it only while the EQ preset is Custom.",
    rows: [["cbass", "Bass", 3], ["cmid", "Mid", 0], ["ctreble", "Treble", -2]].map(([key, title, value]) => ({ type: "slider", key, title, value, min: -6, max: 6, step: 1, words: db })) };

  /* What each press does: the actions the model takes for it. */
  const ACT = { play: "Play or pause", prev: "Previous track", next: "Next track", assist: "Voice assistant", none: "Nothing", cycle: "Noise control", ncoff: "Noise cancelling or off", troff: "Transparency or off", nctr: "Noise cancelling or transparency", up: "Volume up", down: "Volume down", vol: "Volume", lat: "Low latency", mute: "Mute microphone", hang: "Hang up", spatial: "Spatial audio", nexteq: "Next EQ preset" };
  const press = (key, title, value, acts, sub) => ({ type: "choice", key, title, value, sub, options: acts.split(" ").map(a => [a, ACT[a]]) });
  const BOTH = "One setting for both earbuds", HOLD = "cycle ncoff troff nctr assist none", BTN = "none cycle ncoff troff nctr assist spatial mute nexteq";
  const side = (k, name, hold = HOLD, one = BOTH) => [press(`${k}2`, `${name}: double press`, "next", "play prev next assist none"), press(`${k}3`, `${name}: triple press`, "prev", "prev next assist none"),
    press(`${k}h`, `${name}: press and hold`, "cycle", hold, one), press(`${k}d`, `${name}: double press and hold`, "none", "up down assist none")];
  /* The presses and the hold of a model that names its own actions; `none`: a press can do nothing (approved 2026-12-26 by the coordinator, under the owner's delegation). */
  const STEM = (k, name, hold, none = "", triple = true) => [press(`${k}2`, `${name}: double press`, "next", `prev next assist${none}`),
    ...(triple ? [press(`${k}3`, `${name}: triple press`, "prev", `prev next assist${none}`)] : []), press(`${k}h`, `${name}: press and hold`, hold.split(" ")[0], hold + none)];
  const DIAL = "play next prev assist lat none";
  const paired = (word, list) => ({ title: "Paired devices", rows: list.map(([title, value]) => ({ type: "value", title, value })), note: `The list comes from the ${word}. Device Center only reads it.` });

  KIT.brand({
    group: "Nothing and CMF settings",
    devices: [
      { id: "ntear", name: "Pocket Buds", model: "Nothing Ear", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "2.0.9.98" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [...noise(f), dash("Personalised noise cancelling", OFF)] },
          { title: "Sound", rows: [eq("balanced", BASIC), ...bass(f)] },
          { title: "Controls", rows: [wear, latency(), multi(f)] }] }) },
      { id: "ntear2", name: "Desk Buds", model: "Ear (2)", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "1.0.1.101" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [...noise(f, "adaptive"), sw("personal", "Personalised noise cancelling", "on")] },
          { title: "Sound", rows: [eq("voice", BASIC)] },
          curve,
          { title: "Controls", rows: [wear, latency(), multi(f, RESTARTS)] },
          { title: "Gestures", rows: [...STEM("l", "Left", "cycle ncoff troff nctr up down assist"), ...STEM("r", "Right", "cycle ncoff troff nctr up down assist")] }] }) },
      { id: "ntpro2", name: "Studio Buds", model: "CMF Buds Pro 2", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "1.0.1.70" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: noise(f) },
          { title: "Sound", rows: [eq("custom", CMF), ...bass(f), dash("Spatial audio", OFF)] },
          curve,
          { title: "Controls", rows: [wear, latency(), multi(f, RESTARTS)] },
          { title: "Gestures", rows: [...side("l", "Left"), ...side("r", "Right"), press("c1", "Case dial: single press", "play", DIAL), press("c2", "Case dial: double press", "next", DIAL), press("c3", "Case dial: triple press", "prev", DIAL),
            press("ch", "Case dial: press and hold", "assist", "cycle ncoff troff nctr assist lat none"), press("ct", "Case dial: turn", "vol", "vol none"), press("cc2", "Case dial in a call: double press", "mute", "mute none"), press("cc3", "Case dial in a call: triple press", "hang", "hang none")] },
          paired("earbuds", [["Laptop", "This computer"], ["Work phone", "Paired"]])] }) },
      { id: "nthead", name: "Train Cans", model: "Nothing Headphone (1)", brand: "Nothing", cls: "headphones", parts: [{ key: "s", label: "Battery", pct: 83 }], about: { firmware: "1.0.1.52" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: noise(f, "transparency") },
          { title: "Sound", rows: [eq("balanced", BASIC), ...bass(f)] },
          { title: "Custom EQ", rows: [{ type: "value", title: "Custom EQ", value: "Bass +3 dB, Mid 0 dB, Treble -2 dB", sub: ONLY }] },
          { title: "Controls", rows: [sw("wear", "In-ear detection", "on"), latency(), multi(f, undefined, "headphones")] },
          { title: "Gestures", rows: [press("wh", "Wheel: press and hold", "cycle", "none cycle ncoff troff nctr"), press("b1", "Button: single press", "nctr", BTN), press("bh", "Button: press and hold", "assist", BTN)] },
          paired("headphones", [["Laptop", "This computer"], ["Work phone", "Not connected"]])] }) },
      { id: "ntcmf", name: "Gym Buds 2a", model: "CMF Buds 2a", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "1.0.0.21" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [noise3] },
          { title: "Sound", rows: [eq("pop", CMF), ...bass(f)] },
          curve,
          { title: "Controls", rows: [latency(), multi(f)] },
          { title: "Gestures", rows: [...side("l", "Left", HOLD, ""), ...side("r", "Right", HOLD, "")] }] }) },
      { id: "ntneo", name: "Bus Buds", model: "CMF Buds Neo", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "1.0.1.69" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: noise(f) },
          { title: "Sound", rows: [eq("pop", CMF.filter(o => o[0] !== "dirac" && o[0] !== "custom")), sw("bass", "Enhanced bass", "on", undefined, ONLY), dash("Bass level", "Not known on this model yet"), dash("Spatial audio", OFF)] },
          { title: "Controls", rows: [latency(), multi(f)] },
          { title: "Gestures", rows: [...side("l", "Left", "cycle nctr assist none", ""), ...side("r", "Right", "cycle nctr assist none", "")] }] }) },
      { id: "ntopen", name: "Park Buds", model: "Nothing Ear (open)", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "1.0.1.33" },
        /* `kit.model: "shown"`: a model of which everything is only shown. None is left; the app still has the state. */
        page: (d, f) => fv("kit.model") !== "shown" ? { groups: [
          { title: "Sound", rows: [eq("balanced", BASIC)] }, { title: "Controls", rows: [latency(), multi(f)] },
          { title: "Gestures", rows: [...STEM("l", "Left", "up down assist"), ...STEM("r", "Right", "up down assist")] }] } : ({ readOnly: "Device Center only shows the settings of this model. Change them in the Nothing X app.", groups: [
          { title: "Sound", rows: [eq("balanced", BASIC)] }] }) },
      { id: "ntclip", name: "Clip Buds", model: "CMF Clip Pro", brand: "Nothing", cls: "earbuds", parts, about: { firmware: "1.0.0.4" },
        /* `kit.model: "named"`: a model that is only recognised. None is left; the app still has the state. */
        page: (d, f) => fv("kit.model") !== "named" ? { groups: [
          { title: "Sound", rows: [eq("pop", CMF.filter(o => o[0] !== "dirac" && o[0] !== "custom")),
            { type: "reason", text: "Dirac and Custom are turned off for this model until they are checked on a real device." }, dash("Enhanced bass", OFF), dash("Spatial audio", OFF)] },
          { title: "Controls", rows: [latency(), multi(f)] },
          { title: "Gestures", rows: [...STEM("l", "Left", "up down assist", " none", false), ...STEM("r", "Right", "up down assist", " none", false)] }] } : ({ groups: [], readOnly: "The settings of this model are not confirmed yet, so Device Center does not show them." }) }
      , { id: "ntcmfh", name: "Road Cans", model: "CMF Headphone Pro", brand: "Nothing", cls: "headphones", parts: [{ key: "s", label: "Battery", pct: 66 }], about: { firmware: "1.0.1.52" },
        /* The timed power off, from the maker's app alone; after a change the value from before is offered below it. */
        page: () => { const changed = !!fv("ntcmfh.timerbefore", ""); return { groups: [
          { title: "Controls", rows: [
            { type: "choice", key: "off", title: "Turn off after", sub: "We do not know if it also turns off while music plays.", value: changed ? "120 minutes" : "60 minutes",
              options: [["30 minutes"], ["60 minutes"], ["120 minutes"], ["180 minutes"], ["240 minutes"]] },
            changed && { type: "choice", key: "off-before", title: "Turn off after, before the first change", value: "", offer: true,
              options: [["Put back: 60 minutes"]] }] }],
          note: "Every setting shows what the headphones last confirmed. As far as we know, nobody has tried these changes on this model yet: power-off timer. A change counts only when the headphones confirm it." }; } }
    ],
    scenes: {
      "nothing-cmf-timer": ["CMF Headphone Pro: power-off timer", { dev: "ntcmfh" }],
      "nothing-cmf-timer-before": ["CMF Headphone Pro: power-off timer after a change", { dev: "ntcmfh", f: { timerbefore: "1" } }],
      "nothing": ["Nothing Ear", { dev: "ntear" }],
      "nothing-nc-wait": ["Mode waiting", { dev: "ntear", f: { nc: "transparency>nc" } }],
      "nothing-nc-failed": ["Mode not confirmed", { dev: "ntear", f: { nc: "transparency!nc" } }],
      "nothing-level-wait": ["Level waiting", { dev: "ntear", f: { level: "high>low" } }],
      "nothing-eq-wait": ["Preset waiting", { dev: "ntear", f: { eq: "balanced>treble" } }],
      "nothing-eq-unknown": ["Preset with no settled number", { dev: "ntear", f: { "eq.unrec": "0x03 locked" } }],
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
      "nothing-ear2": ["Ear (2): multipoint only read", { dev: "ntear2" }],
      "nothing-pro2": ["CMF Buds Pro 2: curve, gestures, paired devices", { dev: "ntpro2" }],
      "nothing-curve-wait": ["Curve waiting", { dev: "ntpro2", f: { cbass: "3>5" } }],
      "nothing-gesture-wait": ["Gesture waiting", { dev: "ntpro2", f: { l2: "next>play" } }],
      "nothing-gesture-failed": ["Gesture not confirmed", { dev: "ntpro2", f: { l2: "next!play" } }],
      "nothing-headphone": ["Headphone (1): curve only read", { dev: "nthead" }],
      "nothing-ear-open": ["Ear (open)", { dev: "ntopen" }],
      "nothing-open": ["Nothing can be changed (no model is left)", { dev: "ntopen", f: { "kit.model": "shown" } }],
      "nothing-clip-pro": ["CMF Clip Pro", { dev: "ntclip" }],
      "nothing-clip": ["Only recognised (no model is left)", { dev: "ntclip", f: { "kit.model": "named" } }],
      "nothing-cmf2a": ["CMF Buds 2a: no noise cancelling levels", { dev: "ntcmf" }],
      "nothing-neo": ["CMF Buds Neo: bass only read, its level not known", { dev: "ntneo" }]
    }
  });
}
