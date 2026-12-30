/* AirPods and Beats: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names and values are fictional. The modes each model has, and which of them can be chosen, are dc-api's
   (crates/dc-api/src/airpods.rs `mode_choices`). A mode that cannot be chosen has no segment and a line that says why. */
(() => {
  const NO_OFF = "Off works only while Off Listening Mode is on in the earbuds' settings, which Device Center cannot read. Turn noise control off on an iPhone, iPad or Mac.";
  const NO_ADAPTIVE = "Device Center shows Adaptive but cannot turn it on yet. Turn it on with an iPhone, iPad or Mac.";
  const BATTERY_ONLY = "Device Center only shows the battery of this model. Change its settings on an iPhone, iPad or Mac.";
  const OFF = ["off", "off", "Off"], TRANSPARENCY = ["transparency", "transparency", "Transparency"], NC = ["nc", "nc", "Noise Cancelling"];
  const WORDS = { off: "Off", transparency: "Transparency", nc: "Noise cancelling", adaptive: "Adaptive" };
  const noise = options => ({ type: "modes", key: "noise", title: "Noise control", value: "nc", options, words: v => WORDS[v] });
  const ear = value => ({ type: "value", key: "ear", title: "Ear detection", value });
  const buds = (l, r, c) => [{ key: "l", label: "Left", pct: l }, { key: "r", label: "Right", pct: r }, { key: "case", label: "Case", pct: c }];
  /* Reported when the link opens (dc-api `Tune`): approved 2026-12-30 by the coordinator, under the owner's delegation. A setting the
     earbuds did not report has no row. */
  const DATED_NOTE = "Device Center reads these when it opens its link to the earbuds, so a change made elsewhere shows after the next connection. To check a change it may close and reopen that link once. Your audio stays connected.";
  const onOff = (key, title, sub, value) => ({ type: "switch", key, title, sub, value });
  const chips = (key, title, value, options) => ({ type: "choice", key, title, value, options: options.map(o => [o]) });
  const speed = () => chips("speed", "Press speed", "Default", ["Default", "Slower", "Slowest"]);
  const pro = () => ({ title: "Settings", note: DATED_NOTE, rows: [
    onOff("aware", "Conversational awareness", "Lowers what is playing when you talk", "on"),
    onOff("onebud", "Noise cancelling with one earbud", "Keeps noise cancelling on with only one earbud in", "off"),
    onOff("personal", "Personalized volume", "The volume follows your surroundings and your habits", "on"),
    onOff("swipe", "Volume swipe", "Swipe up or down on a stem to change the volume", "on"),
    chips("between", "Time between swipes", "Default", ["Default", "Longer", "Longest"]), speed()] });
  /* Never said back: sent once, never shown as set (approved 2026-12-30 by the coordinator, under the owner's delegation). */
  const cycle = options => ({ type: "send", key: "cycle", title: "Press and hold steps through", sub: "At least two modes. It applies when press and hold is set to noise control.", options });
  const earSwitch = { type: "send", key: "earswitch", title: "Automatic ear detection", sub: "Off: music won't pause when you take an earbud out.", options: ["On", "Off"] };
  const sentOnly = (word, rows) => ({ title: "Sent only", banner: `<b>The ${word} can't confirm these</b> Device Center sends your choice once. The ${word} never say how these are set, so nothing is shown as their setting.`, rows });
  /* A Mac talks to the earbuds itself, so Device Center's own link is opened only when chosen there (approved 2026-12-30 by the
     coordinator, under the owner's delegation). Scene key "maclink": "off" | "on" | "stopped"; unset elsewhere. */
  const MAC_TITLE = "AirPods on a Mac: new, and not tried by us.";
  const MAC_TEXT = "Device Center opens its own link to the earbuds beside the one of macOS. If your AirPods act strangely, turn this off.";
  const MAC_STOPPED = "The link closed twice in a row, so Device Center stopped opening it. Connect tries again.";
  const mac = d => { const s = fv(`${d.id}.maclink`, ""); return s && { text: `<b>${MAC_TITLE}</b> ${MAC_TEXT}${s === "stopped" ? " " + MAC_STOPPED : ""}`,
    buttons: s === "off" ? ["Connect"] : s === "on" ? ["Turn off"] : ["Connect", "Turn off"], closed: s !== "on" }; };
  /* No mode to select: the row says why, and nothing about choosing one. */
  const lines = (d, texts) => fv(`${d.id}.noise.read`, "") ? [] : texts.map(text => ({ type: "reason", text }));
  KIT.brand({
    group: "AirPods and Beats settings",
    devices: [
      { id: "appro", name: "Studio Pods", model: "Apple AirPods Pro 2nd Gen", brand: "Apple", cls: "earbuds", ear: true, parts: buds(99, 100, 17),
        page: d => ({ link: mac(d), groups: mac(d) && mac(d).closed ? [] : [
          { title: "Noise control", rows: [noise([TRANSPARENCY, NC]), ...lines(d, [NO_OFF, NO_ADAPTIVE])] },
          pro(),
          { title: "Controls", rows: [ear("Both in the ear")] },
          sentOnly("earbuds", [cycle(["Transparency + Noise cancelling", "Transparency + Adaptive", "Noise cancelling + Adaptive", "Transparency + Noise cancelling + Adaptive"]), earSwitch])] }) },
      { id: "apmax", name: "Desk Max", model: "Apple AirPods Max", brand: "Apple", cls: "headphones", parts: [{ key: "main", label: "Headphones", pct: 80 }],
        page: () => ({ groups: [{ title: "Noise control", rows: [noise([OFF, TRANSPARENCY, NC])] },
          { title: "Settings", note: DATED_NOTE, rows: [speed()] },
          sentOnly("headphones", [cycle(["Off + Transparency", "Off + Noise cancelling", "Transparency + Noise cancelling", "Off + Transparency + Noise cancelling"])])] }) },
      { id: "ap3", name: "Walk Pods", model: "Apple AirPods 3rd Gen", brand: "Apple", cls: "earbuds", ear: true, parts: buds(71, 68, 45),
        page: () => ({ groups: [{ title: "Settings", note: DATED_NOTE, rows: [speed()] },
          { title: "Controls", rows: [ear("One in the ear, one out of the ear")] },
          sentOnly("earbuds", [earSwitch])] }) },
      { id: "solo4", name: "Gym Beats", model: "Apple Beats Solo 4", brand: "Apple", cls: "headphones", parts: [{ key: "main", label: "Headphones", pct: 62 }],
        page: () => ({ readOnly: BATTERY_ONLY, groups: [] }) },
      { id: "sbuds", name: "Trip Buds", model: "Apple Beats Studio Buds", brand: "Apple", cls: "earbuds", parts: buds(83, 80, 60),
        page: () => ({ readOnly: BATTERY_ONLY, groups: [{ title: "Settings", rows: [
          { type: "value", title: "Noise control", value: null, sub: "How Beats Studio Buds reports and changes its noise control is not confirmed" }] }] }) }
    ],
    scenes: {
      "airpods": ["AirPods Pro 2nd Gen", { dev: "appro" }],
      "airpods-mac-off": ["On a Mac: not chosen, nothing is opened", { dev: "appro", f: { maclink: "off" } }],
      "airpods-mac-on": ["On a Mac: chosen", { dev: "appro", f: { maclink: "on" } }],
      "airpods-mac-stopped": ["On a Mac: given up after it closed twice", { dev: "appro", f: { maclink: "stopped" } }],
      "airpods-volume-wait": ["Volume setting being read back", { dev: "appro", f: { personal: "on>off" } }],
      "airpods-volume-failed": ["Volume setting not confirmed", { dev: "appro", f: { personal: "on!off" } }],
      "airpods-send": ["A value to send is chosen", { dev: "appro", f: { "earswitch.send": "chosen=Off" } }],
      "airpods-send-sent": ["Sent, and not confirmed", { dev: "appro", f: { "earswitch.send": "sent=Off" } }],
      "airpods-wait": ["Mode waiting", { dev: "appro", f: { noise: "nc>transparency" } }],
      "airpods-failed": ["Mode not confirmed", { dev: "appro", f: { noise: "nc!transparency" } }],
      "airpods-adaptive": ["Adaptive is on", { dev: "appro", f: { noise: "adaptive" } }],
      "airpods-off": ["Off is on", { dev: "appro", f: { noise: "off" } }],
      "airpods-ear": ["No earbud moved yet", { dev: "appro", f: { "ear.read": "none:The earbuds report this when one is put in or taken out" } }],
      "airpods-pause": ["Pause when an earbud comes out", { dev: "appro", sub: "f-ear", f: { ear: "ok" } }],
      "airpods-pause-out": ["One earbud out, paused", { dev: "appro", sub: "f-ear", f: { ear: "out", "ear.side": "one" } }],
      "airpods-pause-both": ["Both earbuds out, paused", { dev: "appro", sub: "f-ear", f: { ear: "out", "ear.side": "both" } }],
      "airpods-pause-unknown": ["No earbud moved yet: nothing is paused", { dev: "appro", sub: "f-ear", f: { ear: "unknown" } }],
      "airpods-noanswer": ["Mode did not come", { dev: "appro", f: { "noise.read": "noanswer" } }],
      "airpods-reading": ["Reading", { dev: "appro", f: { "kit.state": "reading" } }],
      "airpods-stale": ["Link lost", { dev: "appro", f: { "kit.link": "stale" } }],
      "airpods-max": ["AirPods Max: Off can be chosen", { dev: "apmax" }],
      "airpods-values": ["AirPods 3rd Gen: press speed and ear detection", { dev: "ap3" }],
      "airpods-battery": ["Beats Solo 4: battery only", { dev: "solo4" }],
      "airpods-unread": ["Beats Studio Buds: noise control not read", { dev: "sbuds" }]
    }
  });
})();
