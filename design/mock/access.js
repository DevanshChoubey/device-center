/* Linux: the rule that opens one keyboard, to be copied. Asked for by the coordinator on 2026-12-27, proposed. Loaded before inputs.js, which calls it.
   Values are made up. Notes: NOTES.md, "The rule for one keyboard".
   State: in.rule = "" | "copied" | "shared" (what is typed comes over the same interface) | "unsure" (the system does not say what the interface is for) | "flatpak" | "depths" (a Wooting keyboard, which tells every program how deep each key is). */
const ACC = (() => {
  const deep = () => which() === "depths";
  const RULE = () => (deep() ? t => t.replaceAll("3434", "31e3").replaceAll("0b10", "1340").replaceAll("0B10", "1340").replaceAll("31e3:", "31E3:") : t => t)(`# Device Center: the settings of the keyboard 3434:0B10, for whoever sits at this computer.
SUBSYSTEM=="hidraw", KERNEL=="hidraw*", ATTRS{bInterfaceNumber}=="01", ENV{DEVICE_CENTER_KEYBOARD}="01"
SUBSYSTEM=="hidraw", KERNEL=="hidraw*", ENV{DEVICE_CENTER_KEYBOARD}=="01", ATTRS{idVendor}=="3434", ATTRS{idProduct}=="0b10", TAG+="uaccess"`);
  const FILE = () => deep() ? "61-device-center-31e3-1340.rules" : "61-device-center-3434-0b10.rules";
  const TITLE = "Allow it for this keyboard";
  const note = (k, t) => `<div class="banner ${k}" role="status">${k === "warn" ? I.warn : I.info}<span class="grow">${t}</span></div>`;
  const step = (n, t, s) => `<div class="row noicon"><span class="try-no" aria-hidden="true">${n}</span><span class="row-main"><span class="row-title">${t}</span><span class="row-sub">${s}</span></span></div>`;
  const which = () => fv("in.rule", "");
  /* Over the page of the keyboard, in place of the words about the rule file, which has no rule for these. */
  const banner = () => note("warn", `<b>Linux does not let Device Center open this keyboard.</b> Device Center does not change that by itself: every program you run could then ${deep() ? "see how deep each key is pressed, and so what you type" : "change the keys of the keyboard"}.`);
  const why = { shared: "What you type comes over the same connection as the settings of this keyboard. A rule would let every program you run read it, so there is none.",
    unsure: "Linux does not say for certain which connection of this keyboard is only for its settings, so there is no rule.",
    flatpak: "The Flatpak version cannot open this keyboard, also with a rule. The other packages can." };
  const ways = d => why[which()] ? fgrp("Access", [`<div class="row noicon"><span class="row-main"><span class="row-title">It can't be allowed here</span><span class="row-sub">${why[which()]}</span></span></div>`])
    : fgrp("Access", [row({ icon: I.hand, color: d.tone, title: TITLE, sub: "A rule for Linux that you copy and install yourself", link: true, go: "sub:in-access" })]);
  const page = d => `<div class="home-head chk-head"><h1>${TITLE}</h1></div>
    ${note("warn", deep() ? `<b>Every program you run can then see how deep each key is pressed, and so what you type.</b> It can also change how the keys react and what they do. Device Center never asks how deep the keys are.`
      : `<b>The price: every program you run can then change what the keys do.</b> With some keyboards it can also read which keys are held down.`)}
    <div class="group-title">The rule for ${d.name}</div><div class="group"><div class="chk-text">${RULE()}</div></div>
    <div class="chk-actions"><button class="btn primary" data-fx="in.rule::copied">Copy the rule</button></div>${which() === "copied" ? `<div class="chk-note">Copied. Paste it into the file of step 1.</div>` : ""}
    ${fgrp("How to install it", [step(1, "Make this file, with the rule in it", `/etc/udev/rules.d/${FILE()}`), step(2, "Run this in a terminal", "sudo udevadm control --reload"), step(3, "Unplug the keyboard and plug it in again", "The page of the keyboard then opens its settings by itself. If it doesn't, check the name of the file and that all three lines are in it, then do steps 2 and 3 again."),
      step(4, "To undo it", "Delete the file, then do steps 2 and 3 again.")])}
    <p class="footnote">Device Center never installs it. ${deep() ? "The rule opens the connection for the settings, which also says how deep each key is." : "The rule opens only the connection for the settings, not the one for what you type."} It counts for every keyboard with the numbers ${deep() ? "31E3:1340" : "3434:0B10"}. We have not tried it on a real keyboard.</p>`;
  const scenes = sc => ({ "Mice and keyboards: access on Linux": {
    "in-access-row": ["The keyboard cannot be opened: a way to allow it", sc("invia", { "in.state": "noaccess" })],
    "in-access": ["The rule for this keyboard", sc("invia", { "in.state": "noaccess" }, { sub: "in-access" })],
    "in-access-copied": ["Copied", sc("invia", { "in.state": "noaccess", "in.rule": "copied" }, { sub: "in-access" })],
    "in-access-depths": ["The same for a Wooting keyboard, which says how deep each key is", sc("invia", { "in.state": "noaccess", "in.rule": "depths" }, { sub: "in-access" })],
    "in-access-shared": ["No rule: what is typed comes the same way", sc("invia", { "in.state": "noaccess", "in.rule": "shared" })],
    "in-access-unsure": ["No rule: it cannot be told", sc("invia", { "in.state": "noaccess", "in.rule": "unsure" })],
    "in-access-flatpak": ["No rule: the Flatpak version", sc("invia", { "in.state": "noaccess", "in.rule": "flatpak" })] } });
  return { banner, ways, page, scenes };
})();
