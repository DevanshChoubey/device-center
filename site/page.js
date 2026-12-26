// Two helps, which the page does without when this file does not run: the button names the visitor's system, and the field
// searches the list in models.js. Nothing is stored or sent.
"use strict";

(function download() {
  const agent = navigator.userAgent;
  const phone = /Android|iPhone|iPad|Mobile/.test(agent) || (/Macintosh/.test(agent) && navigator.maxTouchPoints > 1);
  const system =
    phone ? null
    : /Windows/.test(agent) ? "windows"
    : /Macintosh/.test(agent) ? "macos"
    : /Ubuntu|Debian/.test(agent) ? "debian"
    : /Linux/.test(agent) && !/CrOS/.test(agent) ? "linux"
    : null;
  const how = document.getElementById("get-how");
  if (phone) {
    how.firstChild.data = "It runs on computers, not on phones: Linux, Windows and macOS. ";
    return;
  }
  if (!system) return;
  const card = document.querySelector(`[data-system="${system}"]`);
  const names = { windows: "Windows", macos: "macOS", debian: "Linux", linux: "Linux" };
  document.getElementById("get").textContent = `Download for ${names[system]}`;
  if (system === "linux") {
    // Browsers seldom say which Linux it is, so both ways are marked.
    document.querySelector('[data-system="debian"]').classList.add("yours");
    how.firstChild.data = "Two kinds of files, for Ubuntu and Debian and for other Linux. ";
  } else {
    how.replaceChildren(...[...card.querySelector(".file").childNodes].map((n) => n.cloneNode(true)));
    const more = document.createElement("a");
    more.href = "#download";
    more.textContent = "What to click, and other systems";
    how.append(" ", more);
  }
  card.classList.add("yours");
})();

(function search() {
  const models = window.siteModels;
  if (!models) return;
  const says = {
    tried: ["Tried by an owner, on Linux", ""],
    change: ["Settings can be changed", "Not tried by an owner with this app yet."],
    shown: ["Shown only", "The app shows what it can read, and changes nothing."],
    name: ["Known by name only", "The app says which model it is, and nothing else."],
  };
  const MOST = 8;
  const field = document.getElementById("model");
  const found = document.getElementById("found");
  const results = document.getElementById("results");
  const report = document.querySelector('a[href*="template=device"]').href;

  const words = (text) => text.toLowerCase().normalize("NFKD").match(/[\p{L}\p{N}+]+/gu) || [];
  const list = models.map((entry) => {
    const all = words(`${entry[0]} ${entry[1]}`);
    return { entry, all, joined: all.join(""), model: words(entry[1]).join("") };
  });

  /** How well a model fits: smaller is better, -1 is not at all. */
  function fit({ all, joined, model }, asked, whole) {
    if (model === whole || joined === whole) return 0;
    if (joined.startsWith(whole) || model.startsWith(whole)) return 1;
    if (whole.length > 2 && joined.includes(whole)) return 2;
    const has = (word) => all.some((w) => w.startsWith(word)) || (word.length > 2 && joined.includes(word));
    return asked.every(has) ? 3 : -1;
  }

  function add(parent, kind, text, name) {
    const element = document.createElement(kind);
    element.textContent = text;
    if (name) element.className = name;
    parent.append(element);
    return element;
  }

  function show(entries) {
    results.replaceChildren(...entries.map(([brand, model, state, systems, what]) => {
      const item = document.createElement("li");
      add(item, "h3", `${brand} ${model}`);
      add(item, "p", says[state][0], `state ${state}`);
      const more = [what || says[state][1], systems && `${systems}.`].filter(Boolean).join(" ");
      if (more) add(item, "p", more);
      return item;
    }));
  }

  function answer() {
    const asked = words(field.value);
    const whole = asked.join("");
    if (!whole) {
      found.textContent = "Tried by an owner so far:";
      show(models.filter((m) => m[2] === "tried"));
      return;
    }
    const fits = list
      .map((m, at) => ({ m, at, how: fit(m, asked, whole) }))
      .filter((f) => f.how >= 0)
      .sort((a, b) => a.how - b.how || a.at - b.at)
      .map((f) => f.m.entry);
    show(fits.slice(0, MOST));
    if (!fits.length) {
      found.textContent = "Not in our list. Headphones with Google Fast Pair, keyboards with VIA or Vial, and Logitech devices at a Lightspeed or Bolt receiver can work without being in it. Start the app to see, or ";
      add(found, "a", "ask for it").href = report;
      found.append(".");
    } else if (fits.length > MOST) {
      found.textContent = `The first ${MOST} are shown. Type more of the name to see others.`;
    } else {
      found.textContent = "Versions of a model can differ. The page of your device in the app says what yours has.";
    }
  }

  document.getElementById("search").hidden = false;
  field.addEventListener("input", answer);
  answer();
})();
