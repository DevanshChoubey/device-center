/* Cambridge Audio: demo device and scenes of the settings page (gap G139). The format is described over pageKit in ../index.html.
   Names and values are fictional. The app's side is crates/dc-app/src/view/brands/cambridge.rs.
   The earbuds confirm a noise control change but never say which mode is on, and a touch on an earbud changes it. So no segment is
   ever selected, not even the one just confirmed: the strip's value is never one of its options. After a change the value is that
   mode, and the options get the other set of keys ("off" or "off2"), so the kit draws none of them as on. */
KIT.brand({
  group: "Cambridge Audio settings",
  devices: [{
    id: "a100", name: "Listening Buds", model: "Cambridge Audio Melomania A100", brand: "Cambridge Audio", cls: "earbuds", tone: "#4fb0e8", seen: "yesterday",
    parts: [{ key: "l", label: "Left", pct: 98 }, { key: "r", label: "Right", pct: 100 }, { key: "c", label: "Case", pct: 78 }],
    page: (d, f) => {
      const now = f("noise"), label = { off: "Off", transparency: "Transparency", nc: "Noise cancelling" };
      const name = v => label[String(v).replace("2", "")], set = name(now) && !String(now).endsWith("2") ? "2" : "";
      if (name(now)) delete S.f["a100.noise.refused"]; // a new change ends the line of the last one
      return { groups: [
        { title: "Noise control", rows: [{ type: "modes", key: "noise", title: "Noise control", value: "unsaid",
          options: [["off" + set, "off", "Off"], ["transparency" + set, "transparency", "Transparency"], ["nc" + set, "nc", "Noise Cancelling"]],
          words: v => v === "unsaid" ? "the earbuds do not say which mode is on"
            : v === now ? `the earbuds confirmed ${name(v)}, and a touch on an earbud can change it` : name(v) }] },
        { title: "Sound", rows: [{ type: "switch", key: "mono", title: "Mono", sub: "Plays both channels in both earbuds", value: "off" }] }],
        note: "Mono shows what the earbuds last confirmed." };
    }
  }],
  scenes: {
    "a100": ["Mode not said", { dev: "a100" }],
    "a100-wait": ["Mode waiting", { dev: "a100", f: { noise: "unsaid>transparency" } }],
    "a100-confirmed": ["Mode confirmed, none selected", { dev: "a100", f: { noise: "transparency" } }],
    "a100-failed": ["Mode not confirmed", { dev: "a100", f: { "noise.refused": `Listening Buds did not confirm Transparency. No option is selected. <button class="btn small" data-fx="a100.noise:unsaid>transparency:transparency:unsaid">Try again</button>` } }],
    "a100-mono-wait": ["Mono waiting", { dev: "a100", f: { mono: "off>on" } }],
    "a100-mono-failed": ["Mono not confirmed", { dev: "a100", f: { mono: "off!on" } }],
    "a100-mono-noanswer": ["Mono not read", { dev: "a100", f: { "mono.read": "noanswer" } }],
    "a100-reading": ["First read", { dev: "a100", f: { "kit.state": "reading" } }],
    "a100-busy": ["Another app has the channel", { dev: "a100", f: { "kit.state": "busy" } }],
    "a100-stale": ["Connection lost", { dev: "a100", f: { "kit.link": "stale" } }],
    "a100-off": ["Not connected", { dev: "a100", f: { "kit.link": "off" } }]
  }
});
