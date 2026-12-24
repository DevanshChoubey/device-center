/* Wide windows. Loaded after the main script's helpers; index.html calls WIDE.lay(page) when a page is drawn. The page stays one column in the
   order it has, and the column grows with the window. Up to 875 pt of content it is 700 as before. NOTES.md, "Wide windows". */
const WIDE = (() => {
  const SHARE = .8, MIN = 700, MAX = 1800, HERO = 1100, CARDS = 1144;
  const clampW = (w, lo, hi) => Math.max(lo, Math.min(hi, w));
  const lay = page => {
    page.classList.remove("w-page", "w-hero"); page.style.removeProperty("width"); page.style.removeProperty("--w-cards");
    const w = document.getElementById("content").clientWidth - 56;
    if (S.view === "add" || CHK.open()) return;               // text pages keep their width
    if (S.view === "home") {
      if (w < CARDS) return;
      const n = clampW(Math.floor((w + 12) / 392), 2, 6);
      page.classList.add("w-page"); page.style.width = Math.min(w, n * 440 + (n - 1) * 12) + "px"; page.style.setProperty("--w-cards", n);
      const title = [...page.querySelectorAll(".group-title")].find(t => t.textContent === "Needs attention");
      if (title) title.nextElementSibling.style.width = `calc((100% - ${(n - 1) * 12}px) / ${n} * 2 + 12px)`;
      return;
    }
    const width = clampW(w * SHARE, MIN, MAX);
    if (width <= MIN) return;
    page.classList.add("w-page"); page.style.width = width + "px";
    if (width >= HERO) page.classList.add("w-hero");
  };
  return { lay };
})();
