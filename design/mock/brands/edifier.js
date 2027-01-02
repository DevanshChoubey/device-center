/* Edifier: demo device and scenes of the settings page (gap G138). The format is described over pageKit in ../index.html.
   Names, firmware and values are fictional. The app's side is crates/dc-app/src/view/brands/edifier.rs; the reasons are dc-api's,
   as sentences. "kit.model": "none" is a device with nothing to show, which the app titles "Settings", with no footnote. */
KIT.brand({
  group: "Edifier settings",
  devices: [{
    id: "edifier", name: "Shelf Buds", model: "Edifier headphones or earbuds", brand: "Edifier", cls: "earbuds", tone: "#4fb0e8",
    parts: [{ key: "l", label: "Left", pct: 82 }, { key: "r", label: "Right", pct: 79 }, { key: "c", label: "Case", pct: 55 }],
    about: { firmware: "1.0.1" },
    page: d => {
      const none = fv("kit.model", "") === "none", quiet = fv("edifier.noise.read", "") === "noanswer";
      if (none && fv("edifier.noise.read", "").includes("channel")) Object.assign(d, { parts: d.parts.map(p => ({ ...p, pct: null })), about: {} }); // nothing is read
      return { groups: [{ title: none || quiet ? "Settings" : "Noise control", rows: [
        { type: "modes", key: "noise", title: "Noise control", value: "nc",
          options: [["nc", "nc", "Noise Cancelling"], ["ambient", "transparency", "Ambient"], ["off", "off", "Off"]],
          words: v => ({ nc: "Noise cancelling", ambient: "Ambient sound", off: "Off" })[v] },
        !quiet && { type: "reason", text: "Device Center does not know which Edifier model this is." }] }],
        note: none || quiet ? " " : "" };
    }
  }, {
    // A named model: what it has besides noise control. LDAC is only read.
    id: "edifier-hp", name: "Shelf Headphones", model: "W820NB Double Gold", brand: "Edifier", cls: "headphones", tone: "#c9a86a",
    parts: [{ key: "main", label: "Headphones", pct: 77 }],
    about: { firmware: "1.0.0" },
    page: () => ({ groups: [
      { title: "Noise control", rows: [{ type: "modes", key: "noise", title: "Noise control", value: "nc",
        options: [["nc", "nc", "Noise Cancelling"], ["ambient", "transparency", "Ambient"], ["off", "off", "Off"]],
        words: v => ({ nc: "Noise cancelling", ambient: "Ambient sound", off: "Off" })[v] }] },
      { title: "Sound", rows: [
        { type: "choice", key: "sound", title: "Sound mode", value: "Music", options: [["Music"], ["Game"]] },
        { type: "choice", key: "eq", title: "Equalizer", value: "Classic", options: [["Classic"], ["Pop"], ["Classical"], ["Rock"]] },
        { type: "value", key: "ldac", title: "LDAC", value: "Up to 48 kHz" }] }] })
  }, {
    // Six noise control modes do not fit the strip: chips. The equalizer and the sound mode are only read on this model.
    id: "edifier-six", name: "Travel Buds", model: "NeoBuds Evo", brand: "Edifier", cls: "earbuds", tone: "#7bbf8a",
    parts: [{ key: "l", label: "Left", pct: 64 }, { key: "r", label: "Right", pct: 66 }, { key: "c", label: "Case", pct: 40 }],
    about: { firmware: "1.2.0" },
    page: () => ({ groups: [
      { title: "Noise control", rows: [{ type: "choice", key: "noise", title: "Noise control", value: "Deep",
        options: [["Deep"], ["Comfort"], ["Light"], ["Wind"], ["Ambient"], ["Off"]] }] },
      { title: "Sound", rows: [
        { type: "value", key: "sound", title: "Sound mode", value: "Music" },
        { type: "value", key: "eq", title: "Equalizer", value: "Dynamic" }] }] })
  }, {
    // The same chips with "Adaptive" first, from the maker's app alone.
    id: "edifier-adaptive", name: "Walk Buds 3", model: "NeoBuds Pro 3", brand: "Edifier", cls: "earbuds", tone: "#8a9bd8",
    parts: [{ key: "l", label: "Left", pct: 78 }, { key: "r", label: "Right", pct: 81 }, { key: "c", label: "Case", pct: 52 }],
    about: {},
    page: () => ({ groups: [
      { title: "Noise control", rows: [{ type: "choice", key: "noise", title: "Noise control", value: "Adaptive",
        options: [["Adaptive"], ["Deep"], ["Comfort"], ["Wind"], ["Ambient"], ["Off"]] }] }],
      note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: noise control. A change counts only when the earbuds confirm it." })
  }, {
    // A listed model that says what its taps and holds are: a row of chips for each. The words are dc-api's.
    id: "edifier-touch", name: "Pocket Buds", model: "X5 Lite", brand: "Edifier", cls: "earbuds", tone: "#6fc3b2",
    parts: [{ key: "l", label: "Left", pct: 71 }, { key: "r", label: "Right", pct: 68 }, { key: "c", label: "Case", pct: 90 }],
    about: { firmware: "1.0.0" },
    // After a change, what the tap did before is offered below it.
    page: () => { const changed = !!fv("edifier-touch.tapbefore", ""); return { groups: [
      { title: "Touch controls", rows: [
        { type: "choice", key: "tapl", title: "Left earbud, double tap", value: changed ? "Previous track" : "Play or pause",
          options: [["Monitor mode"], ["Play or pause"], ["Previous track"], ["Volume up"], ["Voice assistant"]] },
        changed && { type: "choice", key: "tapl-before", title: "Left earbud, double tap, before the first change", value: "", offer: true,
          options: [["Put back: Play or pause"]] },
        { type: "choice", key: "tapr", title: "Right earbud, double tap", value: "Next track",
          options: [["Monitor mode"], ["Play or pause"], ["Next track"], ["Volume down"], ["Voice assistant"]] }] }],
      note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: touch controls. A change counts only when the earbuds confirm it." }; }
  }, {
    // A listed model whose answer names a menu of the power-off timer.
    id: "edifier-timer", name: "Night Buds", model: "X3 Lite", brand: "Edifier", cls: "earbuds", tone: "#c98a8a",
    parts: [{ key: "l", label: "Left", pct: 57 }, { key: "r", label: "Right", pct: 60 }, { key: "c", label: "Case", pct: 35 }],
    about: { firmware: "1.0.0" },
    page: () => { const changed = !!fv("edifier-timer.timerbefore", ""); return { groups: [
      { title: "Power", rows: [
        { type: "choice", key: "off", title: "Turn off after", sub: "We do not know if it also turns off while music plays.", value: changed ? "60 minutes" : "30 minutes",
          options: [["Never"], ["10 minutes"], ["20 minutes"], ["30 minutes"], ["60 minutes"], ["90 minutes"]] },
        changed && { type: "choice", key: "off-before", title: "Turn off after, before the first change", value: "", offer: true,
          options: [["Put back: 30 minutes"]] }] }],
      note: "Every setting shows what the earbuds last confirmed. As far as we know, nobody has tried these changes on this model yet: power-off timer. A change counts only when the earbuds confirm it." }; }
  }],
  scenes: {
    "edifier": ["Noise cancelling, model not known", { dev: "edifier" }],
    "edifier-touch": ["Touch controls", { dev: "edifier-touch" }],
    "edifier-touch-before": ["Touch controls after a change", { dev: "edifier-touch", f: { tapbefore: "1" } }],
    "edifier-wait": ["Mode waiting", { dev: "edifier", f: { noise: "nc>ambient" } }],
    "edifier-failed": ["Mode not confirmed", { dev: "edifier", f: { noise: "nc!ambient" } }],
    "edifier-nochannel": ["No control channel", { dev: "edifier", f: { "kit.model": "none", "noise.read": "none:No Edifier control channel found; reconnect the device to try again." } }],
    "edifier-othermodes": ["Modes this app does not know", { dev: "edifier", f: { "kit.model": "none", "noise.read": "none:These earbuds use noise control modes Device Center does not know." } }],
    "edifier-unrec": ["Unrecognised mode", { dev: "edifier", f: { "noise.unrec": "0x09 locked" } }],
    "edifier-reading": ["First read", { dev: "edifier", f: { "kit.state": "reading" } }],
    "edifier-noanswer": ["No answer", { dev: "edifier", f: { "noise.read": "noanswer" } }],
    "edifier-busy": ["Another app has the channel", { dev: "edifier", f: { "kit.state": "busy" } }],
    "edifier-earlier": ["Values from earlier", { dev: "edifier", f: { "kit.state": "earlier" } }],
    "edifier-stale": ["Connection lost", { dev: "edifier", f: { "kit.link": "stale" } }],
    "edifier-hp": ["A named model", { dev: "edifier-hp" }],
    "edifier-hp-wait": ["Named model, sound mode waiting", { dev: "edifier-hp", f: { sound: "Music>Game" } }],
    "edifier-hp-failed": ["Named model, equalizer not confirmed", { dev: "edifier-hp", f: { eq: "Classic!Rock" } }],
    "edifier-timer": ["Power-off timer", { dev: "edifier-timer" }],
    "edifier-timer-before": ["Power-off timer after a change", { dev: "edifier-timer", f: { timerbefore: "1" } }],
    "edifier-six": ["Six noise control modes", { dev: "edifier-six" }],
    "edifier-adaptive": ["Six modes with Adaptive", { dev: "edifier-adaptive" }]
  }
});
