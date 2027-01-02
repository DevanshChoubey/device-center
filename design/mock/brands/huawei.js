/* Huawei and Honor: demo devices and scenes of the settings page. The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional; the modes, levels and presets of a model are dc-protocol's (huawei/models.rs). */
(() => {
  const MODE = { nc: "Noise cancelling", off: "Off", aware: "Awareness" };
  const LEVEL = { dynamic: "Dynamic", cozy: "Cozy", general: "General", ultra: "Ultra" };
  // Honor's own words, on the Earbuds 3 Pro alone.
  const HONOR_LEVEL = { intelligent: "Intelligent", cozy: "Cozy", moderate: "Moderate", ultra: "Ultra" };
  const TAPS = [["play", "Play or pause"], ["next", "Next track"], ["prev", "Previous track"], ["assist", "Voice assistant"], ["none", "Nothing"]];
  const HOLD = [["nc", "Noise control"], ["assist", "Voice assistant"], ["none", "Nothing"]];
  const STEPS = [["all", "Noise cancelling, awareness and off"], ["na", "Noise cancelling and awareness"], ["no", "Noise cancelling and off"], ["ao", "Awareness and off"]];
  const NOT_NOISE = "Available while press and hold is set to noise control.";
  const TRIED = "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: double tap, press and hold, swipe. They come from the maker's own app. A change counts only when the earbuds confirm it.";
  const pick = (key, title, value, options, more) => ({ type: "choice", key, title, value, options, ...more });
  const NOT_SAID = "Available while noise cancelling is on. These earbuds have not said their level since they connected, so a change of the mode sets it to Intelligent.";
  const NO_WAY_BACK = "The earbuds use a value Device Center could not set again, so it does not replace it.";
  const modes = (...m) => ({ type: "modes", key: "nc", title: "Noise control", value: "nc", words: v => MODE[v],
    options: m.map(v => [v, { nc: "nc", off: "off", aware: "transparency" }[v], v === "nc" ? "Noise Cancelling" : MODE[v]]) });
  const wear = { type: "switch", key: "wear", title: "Wearing detection", sub: "The earbuds pause the music when you take one out", value: "on" };
  const parts = [{ key: "l", label: "Left", pct: 80 }, { key: "r", label: "Right", pct: 85 }, { key: "c", label: "Case", pct: 60 }];
  KIT.brand({
    group: "Huawei and Honor settings",
    devices: [
      { id: "hw", name: "Demo FreeBuds", model: "HUAWEI FreeBuds 6i", brand: "Huawei", cls: "earbuds", parts, about: { firmware: "1.0.0.100" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [
            modes("nc", "off", "aware"),
            // The app reads the level only while noise cancelling is on.
            f("nc") === "" || f("nc") === "nc"
              ? { type: "choice", key: "level", title: "Noise cancelling level", value: "dynamic", options: Object.entries(LEVEL) }
              : { type: "value", title: "Noise cancelling level", value: null, sub: "Available while noise cancelling is on." } ] },
          { title: "Sound", rows: [
            { type: "choice", key: "eq", title: "Equalizer", value: "default", options: [["default", "Default"], ["bass", "Bass"], ["treble", "Treble"], ["voice", "Voice"]] },
            { type: "switch", key: "latency", title: "Low latency", value: "off" } ] },
          { title: "Wearing", rows: [
            wear,
            { type: "value", title: "Left earbud in your ear", value: "Yes" },
            { type: "value", title: "Right earbud in your ear", value: "No" } ] } ] }) },
      // The gestures of Huawei's own app: each earbud has its taps and its press and hold, both share the swipe.
      { id: "hwg", name: "Demo 6i", model: "HUAWEI FreeBuds 6i", brand: "Huawei", cls: "earbuds", parts, about: { firmware: "1.0.0.100" },
        page: (d, f) => ({ note: TRIED, groups: [
          { title: "Gestures", rows: [
            pick("tl", "Double tap, left", "play", TAPS),
            pick("tr", "Double tap, right", "next", TAPS),
            pick("t3l", "Triple tap, left", "prev", TAPS.filter(t => ["next", "prev", "none"].includes(t[0]))),
            pick("t3r", "Triple tap, right", "next", TAPS.filter(t => ["next", "prev", "none"].includes(t[0]))),
            pick("hl", "Press and hold, left", "nc", HOLD, { locked: f("hl.unrec") && NO_WAY_BACK }),
            pick("hr", "Press and hold, right", "assist", HOLD),
            pick("sl", "Noise modes to step through, left", "all", STEPS, { locked: !["", "nc"].includes(f("hl")) && NOT_NOISE }),
            pick("sr", "Noise modes to step through, right", "no", STEPS, { locked: f("hr") !== "nc" && NOT_NOISE }),
            pick("sw", "Swipe", "vol", [["vol", "Volume"], ["none", "Nothing"]]) ] } ] }) },
      // One double tap for both earbuds, and the pinch: each pinch does one thing or nothing.
      { id: "hw7", name: "Demo 7", model: "HUAWEI FreeBuds 7", brand: "Huawei", cls: "earbuds", parts, about: { firmware: "1.0.0.100" },
        page: () => ({ note: TRIED, groups: [
          { title: "Gestures", rows: [
            pick("t", "Double tap", "play", [["play", "Play or pause"], ["none", "Nothing"]]),
            pick("sw", "Swipe", "vol", [["vol", "Volume"], ["none", "Nothing"]]),
            { type: "switch", key: "p1", title: "Pinch once", sub: "Plays or pauses", value: "on" },
            { type: "switch", key: "p2", title: "Pinch twice", sub: "Next track", value: "on" },
            { type: "switch", key: "p3", title: "Pinch three times", sub: "Previous track", value: "off" },
            pick("pl", "Pinch and hold, left", "nc", HOLD),
            pick("pr", "Pinch and hold, right", "nc", HOLD) ] } ] }) },
      // No noise control; the swipe is set for each earbud.
      { id: "hwclip", name: "Demo Clip", model: "HUAWEI FreeClip 2", brand: "Huawei", cls: "earbuds", parts, about: { firmware: "1.0.0.100" },
        page: () => ({ note: TRIED, groups: [
          { title: "Gestures", rows: [
            pick("tl", "Double tap, left", "play", TAPS),
            pick("tr", "Double tap, right", "next", TAPS),
            pick("hl", "Press and hold, left", "assist", HOLD.slice(1)),
            pick("hr", "Press and hold, right", "assist", HOLD.slice(1)),
            pick("swl", "Swipe, left", "vol", [["vol", "Volume"], ["track", "Next or previous track"], ["none", "Nothing"]]),
            pick("swr", "Swipe, right", "track", [["vol", "Volume"], ["track", "Next or previous track"], ["none", "Nothing"]]) ] } ] }) },
      // The older layout: a double tap for each earbud, and one press and hold that is a choice of noise modes. Only what the
      // earbuds list is offered.
      { id: "hw3i", name: "Demo 3i", model: "HUAWEI FreeBuds 3i", brand: "Huawei", cls: "earbuds", parts, about: { firmware: "1.0.0.100" },
        page: () => ({ note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: double tap, press and hold. They come from the maker's own app. A change counts only when the earbuds confirm it.", groups: [
          { title: "Gestures", rows: [
            pick("tl", "Double tap, left", "play", TAPS.slice(0, 4).concat([["nc", "Noise control"]], TAPS.slice(4))),
            pick("tr", "Double tap, right", "next", TAPS.slice(0, 4).concat([["nc", "Noise control"]], TAPS.slice(4))),
            pick("hold", "Press and hold", "all", [STEPS[2], STEPS[0], STEPS[1], STEPS[3], ["none", "Nothing"]]) ] } ] }) },
      // Headphones with one battery; the touch controls can be locked.
      { id: "hwst", name: "Demo Studio", model: "HUAWEI FreeBuds Studio", brand: "Huawei", cls: "headphones", parts: [{ key: "s", label: "Battery", pct: 70 }], about: { firmware: "1.0.0.100" },
        page: () => ({ note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: touch controls. They come from the maker's own app. A change counts only when the earbuds confirm it.", groups: [
          { title: "Gestures", rows: [{ type: "switch", key: "touch", title: "Touch controls", sub: "Off locks them: a touch on the headphones does nothing", value: "on" }] } ] }) },
      // Its equalizer is in one source only: tried in try-it.js.
      { id: "hwse", name: "Demo SE 2", model: "HUAWEI FreeBuds SE 2", brand: "Huawei", cls: "earbuds", parts, about: { firmware: "5.0.0.110" },
        page: () => ({ groups: [
          { title: "Sound", rows: [{ type: "switch", key: "latency", title: "Low latency", value: "off" }] },
          { title: "Wearing", rows: [wear] } ] }) },
      { id: "honor", name: "Demo X5s", model: "HONOR CHOICE Earbuds X5s Pro", brand: "Honor", cls: "earbuds", parts, about: { firmware: "1.0.0.1" },
        page: () => ({ groups: [
          { title: "Noise control", rows: [modes("nc", "off", "aware")] },
          { title: "Wearing", rows: [{ ...wear, readOnly: "The earbuds answer this change and do not make it." }] } ] }) },
      { id: "honor3", name: "Demo Earbuds 3", model: "HONOR Earbuds 3 Pro", brand: "Honor", cls: "earbuds", parts, about: { firmware: "6.0.0.100" },
        page: (d, f) => ({ groups: [
          { title: "Noise control", rows: [
            modes("nc", "off", "aware"),
            f("nc") === "" || f("nc") === "nc"
              ? { type: "choice", key: "level", title: "Noise cancelling level", value: "intelligent", options: Object.entries(HONOR_LEVEL) }
              : { type: "value", title: "Noise cancelling level", value: null, sub: f("said") === "no" ? NOT_SAID : "Available while noise cancelling is on." },
            { type: "switch", key: "ai", title: "AI awareness", sub: "The earbuds go to awareness while you speak", value: "on" },
            { type: "choice", key: "time", title: "Goes back after", value: "10", options: [["5", "5 seconds"], ["10", "10 seconds"], ["30", "30 seconds"]],
              locked: f("ai") === "off" && "Available while AI awareness is on." } ] },
          { title: "Gestures", rows: [
            { type: "choice", key: "tl", title: "Double tap, left", value: "play", options: TAPS, locked: f("tl.unrec") && NO_WAY_BACK },
            { type: "choice", key: "tr", title: "Double tap, right", value: "next", options: TAPS },
            { type: "choice", key: "hold", title: "Press and hold", value: "nc", options: [["nc", "Noise control"], ["none", "Nothing"]] },
            pick("steps", "Noise modes to step through", "all", STEPS) ] },
          { title: "Wearing", rows: [
            wear,
            { type: "value", title: "Left earbud in your ear", value: "Yes" },
            { type: "value", title: "Right earbud in your ear", value: "No" } ] } ] }) } ],
    scenes: {
      "huawei": ["Huawei", { dev: "hw" }],
      "huawei-off": ["Level while noise control is off", { dev: "hw", f: { nc: "off" } }],
      "huawei-wait": ["Mode waiting", { dev: "hw", f: { nc: "nc>aware" } }],
      "huawei-failed": ["Level not confirmed", { dev: "hw", f: { level: "dynamic!cozy" } }],
      "huawei-unrec": ["Preset not known", { dev: "hw", f: { "eq.unrec": "0x64" } }],
      "huawei-reading": ["Reading", { dev: "hw", f: { "kit.state": "reading" } }],
      "huawei-noanswer": ["No answer", { dev: "hw", f: { "kit.state": "noanswer" } }],
      "huawei-busy": ["Another app has the channel", { dev: "hw", f: { "kit.state": "busy" } }],
      "huawei-stale": ["Link lost", { dev: "hw", f: { "kit.link": "stale" } }],
      "huawei-gestures": ["Gestures", { dev: "hwg" }],
      "huawei-gestures-unrec": ["Press and hold not known", { dev: "hwg", f: { "hl.unrec": "0x0F" } }],
      "huawei-gestures-pinch": ["Pinch, and one double tap for both", { dev: "hw7" }],
      "huawei-gestures-clip": ["Swipe for each earbud", { dev: "hwclip" }],
      "huawei-gestures-3i": ["Press and hold as a choice of noise modes", { dev: "hw3i" }],
      "huawei-studio": ["Touch controls of the headphones", { dev: "hwst" }],
      "huawei-honor": ["Honor", { dev: "honor" }],
      "huawei-honor-3": ["Honor with gestures", { dev: "honor3" }],
      "huawei-honor-3-off": ["Off, AI awareness off, level not said yet", { dev: "honor3", f: { nc: "off", said: "no", ai: "off" } }],
      "huawei-honor-3-wait": ["Press and hold waiting", { dev: "honor3", f: { hold: "nc>none" } }],
      "huawei-honor-3-failed": ["Steps not confirmed", { dev: "honor3", f: { steps: "all!na" } }],
      "huawei-honor-3-unrec": ["Double tap not known", { dev: "honor3", f: { "tl.unrec": "0x0B" } }]
    }
  });
})();
