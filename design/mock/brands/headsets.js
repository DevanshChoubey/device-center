/* Gaming headsets with a USB dongle: demo devices and scenes of the settings page (gap G152). The format is described over pageKit
   in ../index.html; "dongle" there says what is different for a headset that is no Bluetooth device. Values are fictional. What each
   model has is dc-api's (docs/headset-id-audit.md, "Models"). */
const HEADSET = {
  one: (pct, more) => [{ key: "one", label: "Headset", pct, ...more }],
  nova: () => ({ groups: [
    { title: "Microphone", rows: [HEADSET.levels()] },
    { title: "Game and chat", rows: [{ type: "value", key: "balance", title: "Balance", value: "Game 100% · Chat 60%", sub: "Turn the dial on the headset to change it" }] },
    { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "5", "10", "15", "30", "45", "60", "75", "90"])] }] }),
  levels: () => ({ type: "choice", key: "side", title: "Hear your own voice", sub: "Also called sidetone or microphone monitoring", value: "1",
    options: [["0", "Off"], ["1", "Low"], ["2", "Medium"], ["3", "High"]] }),
  loud: () => ({ type: "slider", key: "side", title: "Hear your own voice", sub: "Also called sidetone or microphone monitoring", value: 30, min: 0, max: 100, words: v => v === "0" ? "Off" : `${v} of 100` }),
  timer: (value, minutes) => ({ type: "choice", key: "timer", title: "Turn off when not used", sub: "Minutes until an unused headset switches itself off", value,
    options: minutes.map(m => [m, m === "0" ? "Never" : m]), words: m => m === "0" ? "Never" : m === "1" ? "1 minute" : `${m} minutes` }),
  no: (title, text) => ({ type: "value", title, value: null, sub: text })
};
KIT.brand({
  group: "Gaming headsets with a USB dongle",
  devices: [
    { id: "hsnova", name: "SteelSeries Arctis Nova 7 Gen 2", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(80), page: HEADSET.nova },
    { id: "hsnovacharging", name: "SteelSeries Arctis Nova 7 Gen 2", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(80, { charging: true }), page: HEADSET.nova },
    { id: "hsold", name: "SteelSeries Arctis Nova 7 or 7X", model: "Headset with a USB dongle", brand: "SteelSeries", cls: "headphones", dongle: true, tone: "#e8743b",
      parts: HEADSET.one(null, { word: "Normal" }),
      page: () => ({ readOnly: "This headset does not say what it is set to, so a change could not be checked. Change it in the maker's app.", groups: [
        { title: "Game and chat", rows: [{ type: "value", key: "balance", title: "Balance", value: "Game 100% · Chat 100%" }] }] }) },
    { id: "hslogi", name: "Logitech G733", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { word: "High" }),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.loud()] },
        { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "2", "5", "10", "15", "30"])] }] }) },
    { id: "hslogilow", name: "Logitech G733", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { word: "Low" }),
      page: () => D.hslogi && KIT.pages.hslogi ? KIT.pages.hslogi() : { groups: [] } },
    { id: "hslogicharging", name: "Logitech G733", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { note: "charging, level not reported while charging" }),
      page: () => D.hslogi && KIT.pages.hslogi ? KIT.pages.hslogi() : { groups: [] } },
    { id: "hsprox", name: "Logitech PRO X Wireless", model: "Headset with a USB dongle", brand: "Logitech", cls: "headphones", dongle: true, tone: "#2f9bd6",
      parts: HEADSET.one(null, { word: "High" }),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.loud()] },
        { title: "Power", rows: [HEADSET.timer("30", ["0", "1", "2", "5", "10", "15", "30"])] }] }) },
    { id: "hsvoid", name: "Corsair Void Elite Wireless", model: "Headset with a USB dongle", brand: "Corsair", cls: "headphones", dongle: true, tone: "#d9b62c",
      parts: HEADSET.one(62),
      page: () => ({ readOnly: "Device Center only reads the battery of this model.", groups: [{ title: "Settings", rows: [
        HEADSET.no("Hear your own voice", "What is known about changing it on this model is contradictory, so Device Center does not try."),
        HEADSET.no("Turn off when not used", "How to change it on this model is not known.")] }] }) },
    { id: "hscloud", name: "HyperX Cloud III S Wireless", model: "Headset with a USB dongle", brand: "HyperX", cls: "headphones", dongle: true, tone: "#d64545",
      parts: HEADSET.one(97),
      page: (d, f) => ({ groups: [
        { title: "Microphone", rows: [{ type: "choice", key: "side", title: "Hear your own voice", sub: "Also called sidetone or microphone monitoring", value: fv("kit.model") === "unsaid" ? "unsaid" : "1", options: [["0", "Off"], ["1", "On"]],
          words: v => ({ unsaid: "the headset says it only after a change", 0: "Off", 1: "On" })[v] }] },
        { title: "Power", rows: [HEADSET.timer("20", ["10", "20", "30"])] }] }) },
    { id: "hsalpha", name: "HyperX Cloud Alpha Wireless", model: "Headset with a USB dongle", brand: "HyperX", cls: "headphones", dongle: true, tone: "#d64545",
      parts: HEADSET.one(54),
      page: () => ({ groups: [
        { title: "Microphone", rows: [HEADSET.no("Hear your own voice", "How to change it on this model is not confirmed yet.")] },
        { title: "Power", rows: [HEADSET.timer("20", ["0", "10", "20", "30"])] }] }) }
  ],
  scenes: {
    "headset": ["Arctis Nova 7 Gen 2", { dev: "hsnova" }],
    "headset-charging": ["Charging", { dev: "hsnovacharging" }],
    "headset-side-wait": ["Sidetone waiting", { dev: "hsnova", f: { side: "1>3" } }],
    "headset-side-failed": ["Sidetone not confirmed", { dev: "hsnova", f: { side: "1!3" } }],
    "headset-timer-wait": ["Timer waiting", { dev: "hsnova", f: { timer: "30>60" } }],
    "headset-timer-failed": ["Timer not confirmed", { dev: "hsnova", f: { timer: "30!60" } }],
    "headset-reading": ["First read in flight", { dev: "hsnova", f: { "kit.state": "reading" } }],
    "headset-off": ["Headset off, dongle plugged in", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "off" } }],
    "headset-off-new": ["Headset off, nothing read yet", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "offnew" } }],
    "headset-noanswer": ["No answer", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "noanswer" } }],
    "headset-failed": ["The system reports an error", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "failed" } }],
    "headset-unplugged": ["Dongle unplugged", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "unplugged" } }],
    "headset-noaccess": ["No access to the dongle", { dev: "hsnova", f: { "kit.link": "off", "kit.dongle": "noaccess" } }],
    "headset-noaccess-battery": ["No access, battery from Linux", { dev: "hsvoid", f: { "kit.dongle": "noaccess" } }],
    "headset-steps": ["Nova 7, first firmware: values can only be sent", { dev: "hsold" }],
    "headset-logitech": ["Logitech G733: battery in words", { dev: "hslogi" }],
    "headset-logitech-low": ["Logitech G733: battery low", { dev: "hslogilow" }],
    "headset-logitech-charging": ["Logitech G733: charging, no level", { dev: "hslogicharging" }],
    "headset-logitech-wait": ["Logitech G733: level waiting", { dev: "hslogi", f: { side: "30>60" } }],
    "headset-prox": ["PRO X Wireless: sidetone and timer", { dev: "hsprox" }],
    "headset-corsair": ["Corsair Void Elite: battery only", { dev: "hsvoid" }],
    "headset-hyperx": ["Cloud III S: on or off, no Never", { dev: "hscloud" }],
    "headset-alpha": ["Cloud Alpha Wireless: timer only", { dev: "hsalpha" }],
    "headset-home-low": ["Home: headset battery low", { view: "home", dev: "hslogilow" }],
    "headset-home-failed": ["Home: change not confirmed", { view: "home", dev: "hsnova", f: { side: "1!3" } }],
    "headset-hyperx-unsaid": ["Cloud III S that does not answer for its sidetone", { dev: "hscloud", f: { "kit.model": "unsaid", side: "unsaid" } }]
  }
});
