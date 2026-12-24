/* Wide windows (gap: "why doesn't it scale the middle on my ultrawide?"). Loaded after the main script's helpers; index.html calls WIDE.lay(page)
   when a page is drawn. Below 1144 pt of content it does nothing, so every approved scene is as before. NOTES.md, "Wide windows".
   A page is cut into parts at its group titles, in the order they have in one column; a part's column comes from its title, never from its height. */
const WIDE = (() => {
  const GAP = 24, MIN = 560, MAX = 720, TWO = 2 * MIN + GAP;
  const SIDE = { from: 1700, small: 440, large: 520 };      // the hero as a column of its own, which stays in view
  /* [with two columns, with three]. A part goes at most one column further than the part before it, and never back. */
  const PLACE = {
    "Noise control": [0, 0], "Listening mode": [0, 0], Earbuds: [0, 0], Microphone: [0, 0], Readings: [0, 0], "Google Fast Pair": [0, 0], Settings: [0, 0], General: [0, 0],
    DPI: [0, 0], Buttons: [0, 0], Wheel: [0, 0], Profile: [0, 0], Keys: [0, 0], "Headphones and earbuds": [0, 0],
    Sound: [0, 1], Equalizer: [0, 1], "Custom curve": [0, 1], "Game and chat": [0, 1],
    Controls: [1, 1], "Touch controls": [1, 1], "JBL controls": [1, 1], Lighting: [1, 1], Shortcuts: [1, 1], "Other devices": [1, 1]
  };
  const LAST = [1, 2];
  const clampW = (w, lo, hi) => Math.max(lo, Math.min(hi, w));
  /* The parts of the page: what stands before the first title, then a part per title with all that follows it. */
  const cut = page => {
    const top = [], parts = [];
    for (const el of [...page.children]) { if (el.classList.contains("group-title")) parts.push([]); (parts.length ? parts.at(-1) : top).push(el); }
    return { top, parts };
  };
  const box = (cls, w, els) => { const b = document.createElement("div"); b.className = cls; b.style.width = w + "px"; b.append(...els); return b; };
  const sheet = (page, widths, columns, side) => {
    const s = document.createElement("div"); s.className = "w-sheet";
    if (side) s.append(side);
    columns.forEach((els, i) => s.append(box("w-col", widths[i], els)));
    page.append(s);
  };
  const columnsOf = (parts, n) => {
    const out = Array.from({ length: n }, () => []); let at = -1;
    for (const p of parts) {
      const title = p[0].textContent.trim(), place = (PLACE[title] || (title.startsWith("Settings of profile ") ? [0, 0] : LAST))[n - 2];
      at = at < 0 ? 0 : clampW(place, at, Math.min(at + 1, n - 1)); out[at].push(...p);
    }
    return out;
  };
  const lay = page => {
    page.classList.remove("w-page", "w-draw"); page.style.removeProperty("width"); page.style.removeProperty("--w-cards");
    const w = document.getElementById("content").clientWidth - 56;
    if (w < TWO || S.view === "add" || CHK.open()) return;   // text pages keep their width
    const { top, parts } = cut(page), hero = page.querySelector(":scope > .hero");
    if (S.view === "home") {
      const n = clampW(Math.floor((w + 12) / 392), 2, 6), whole = Math.min(w, n * 440 + (n - 1) * 12);
      page.classList.add("w-page"); page.style.width = whole + "px"; page.style.setProperty("--w-cards", n);
      const alerts = parts.find(p => p[0].textContent === "Needs attention");
      if (alerts) alerts[1].style.width = `calc((100% - ${(n - 1) * 12}px) / ${n} * 2 + 12px)`;
      return;
    }
    const fixed = S.view === "batteries" ? 2 : 0;             // its groups come and go with the devices, so it has two columns whatever is in them
    if (parts.length < 2 && !(fixed && parts.length)) return; // one group: the readable width stays
    page.classList.add("w-page");
    const draw = page.querySelector(".in-draw");
    if (draw) {                                              // the drawing takes the width, what belongs to it stands beside it
      const side = clampW(Math.round(w * .36), 520, 640), wide = Math.min(w - GAP - side, 1180);
      page.classList.add("w-draw"); page.style.width = wide + GAP + side + "px";
      const at = parts.findIndex(p => p.some(el => el.contains(draw)));
      for (const el of parts.slice(0, at).flat()) el.style.maxWidth = MAX + "px";   // a question that comes first stays above
      return sheet(page, [wide, side], [parts[at], parts.slice(at + 1).flat()]);
    }
    if (hero && w >= SIDE.from) {
      const three = w >= SIDE.small + 3 * (MIN + GAP), n = three ? 3 : 2, side = clampW(w - n * (MAX + GAP), SIDE.small, SIDE.large);
      const col = Math.min(MAX, Math.floor((w - side - n * GAP) / n));
      page.style.width = side + n * (col + GAP) + "px";
      return sheet(page, Array(n).fill(col), columnsOf(parts, n), box("w-side", side, top));
    }
    const n = fixed || Math.min(parts.length, w >= 3 * MIN + 2 * GAP && !hero ? 3 : 2), col = Math.min(MAX, Math.floor((w - (n - 1) * GAP) / n));
    page.style.width = n * col + (n - 1) * GAP + "px";
    sheet(page, Array(n).fill(col), columnsOf(parts, n));
  };
  return { lay };
})();
