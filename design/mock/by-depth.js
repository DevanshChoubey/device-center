/* One key that does up to four things by how deep it is: a fourth choice on the page "Second jobs" (magnetic.js), only with in.deepjob, so every approved scene is as before.
   Loaded before magnetic.js. Values are made up. Notes: NOTES.md, "By depth". State: in.four "w.pnnl_lshift.npln": up to four keys, and for each what it does at the four points
   (n nothing, t tap, p press, l let go); in.cell the point that is open, "0.1"; in.at the two depths; in.own a keyboard whose points are not chosen; in.sure "no" one whose sources disagree on the second point. */
const BYD = (() => {
  const POINTS = [["Down, first", "first"], ["Down, second", "second"], ["Up, second", "second"], ["Up, first", "first"]], DOES = { n: "Nothing", t: "Tap", p: "Press", l: "Let go" }, MOST = 4;
  const on = () => fv("in.deepjob", "") === "1", read = t => (t || "").split("_").filter(Boolean).map(x => { const [key, does] = x.split("."); return { key, does }; }), write = a => a.map(x => `${x.key}.${x.does}`).join("_");
  const four = () => read(fv("in.four", ""));
  /* Nothing may stay pressed on any way of the key: pressed only a little (first point down, first point up), or past the second point, once or several times. */
  const after = (does, way) => way.reduce((down, i) => does[i] === "p" ? true : does[i] === "n" ? down : false, false);
  const stuck = does => after(does, [0, 3]) ? "only a little" : after(does, [0, 1, 2, 3]) || after(does, [0, 1, 2, 1, 2, 3]) ? "all the way" : "";
  const wrong = (all, name, key) => { const x = all.find(q => stuck(q.does)); if (x) return `${name(x.key)} can stay pressed when you press ${x.key === key ? "it" : name(key)} ${stuck(x.does)}. Choose "Let go" for "Up, first".`; const e = all.find(q => !/[tp]/.test(q.does)); return e ? `${name(e.key)} does nothing yet. Choose a point.` : ""; };
  const body = ({ ui, name, off, key }) => { const all = four(), [r, c] = fv("in.cell", "").split(".").map(Number), open = fv("in.cell", "") !== "" && all[r], [first, second] = fv("in.at", "0.8,3.0").split(","), picking = fv("in.pick", "") === "1";
    const slide = (t, sub, v, min, max) => fr(t, sub, `<span class="row-value">${v} mm</span>`) + `<div class="in-slide" style="padding:0 16px 12px"><input type="range" min="${min}" max="${max}" value="${Math.round(v * 10)}" aria-label="${t}" ${off ? "disabled" : ""}></div>`;
    const cell = (x, i, p) => { const d = x.does[p], is = open && r === i && c === p; return `<button class="chip" style="flex:1 1 0;justify-content:center;${d === "n" ? "opacity:.65" : ""}" aria-pressed="${is}" aria-label="${name(x.key)}, ${POINTS[p][0].toLowerCase()}: ${DOES[d].toLowerCase()}" ${off ? "disabled" : ""} data-fx="${ui("cell", is ? "" : `${i}.${p}`)}">${DOES[d]}</button>`; };
    const set = d => write(all.map((x, i) => i === r ? { ...x, does: x.does.slice(0, c) + d + x.does.slice(c + 1) } : x));
    const head = `<div style="display:flex;gap:6px;padding:10px 16px 2px;font-size:12px;color:var(--text-2a)"><span style="flex:0 0 112px"></span>${POINTS.map(p => `<span style="flex:1 1 0;text-align:center">${p[0]}</span>`).join("")}<span style="flex:0 0 74px"></span></div>`;
    const rows = all.map((x, i) => `<div style="display:flex;gap:6px;align-items:center;padding:5px 16px" role="group" aria-label="${name(x.key)}"><span style="flex:0 0 112px" class="row-title">${name(x.key)}</span>${[0, 1, 2, 3].map(p => cell(x, i, p)).join("")}<button class="btn small" style="flex:0 0 74px" aria-label="Remove ${name(x.key)}" ${off ? "disabled" : ""} data-fx="${ui("four", write(all.filter((_, q) => q !== i)))}">Remove</button></div>
        ${open && r === i ? `<div class="f-pick" style="padding:6px 16px 10px 134px"><span class="chips" role="group" aria-label="${name(x.key)}, ${POINTS[c][0].toLowerCase()}">${Object.entries(DOES).map(([d, l]) => `<button class="chip" aria-pressed="${x.does[c] === d}" ${x.does[c] === d ? "" : `data-fx="${ui("four", set(d))}"`}>${l}</button>`).join("")}</span></div>` : ""}`).join("");
    const own = fv("in.own", "") === "1";
    return (own ? fr("Where the points are", "The first is how deep the key must go. The second is all the way down.", "") : slide("First point", "Where the first things happen on the way down, and on the way up a little above it", first, 5, 25) + slide("Second point", fv("in.sure", "") === "no" ? "Further down than the first point. On this keyboard it may stay at 3.2 mm whatever you choose: the sources disagree." : "Further down. The first point is always above it.", second, 10, 38))
      + fr("What is typed", `Up to four keys. "Tap" is a short press, "Press" holds the key until "Let go".${all.some(x => x.does[3] === "t") ? ' A tap at "Up, first" comes only when the key was past the second point.' : ""}`, `<button class="btn small" ${off || all.length >= MOST ? "disabled" : ""} data-fx="${ui("pick", picking ? "" : "1")}">${picking ? "Cancel" : "Add a key…"}</button>`)
      + (all.length ? head + rows + `<div style="height:8px"></div>` : ""); };
  const foot = (name, key) => { const all = four(); return all.length ? wrong(all, name, key) : "Add a key first."; };
  const note = () => fv("in.sure", "") === "no" && four().length ? `The second point may be at 3.2 mm and not at ${fv("in.at", "0.8,3.0").split(",")[1]} mm: the sources disagree about this keyboard.` : "";
  const scenes = s => { const b = f => s({ "in.deepjob": "1", "in.key": "w", "in.job": "deep4", ...f }), run = "w.pnnl_lshift.npln";
    return { "Mice and keyboards: one key, four things by depth": {
      "in-more-deep": ["By depth: nothing chosen yet", b({})],
      "in-more-deep-ready": ["By depth: walk, and run when it is all the way down", b({ "in.four": run })],
      "in-more-deep-open": ["By depth: what happens at one point", b({ "in.four": run, "in.cell": "1.1" })],
      "in-more-deep-stuck": ["By depth: a key that would stay pressed", b({ "in.four": "w.pnnl_lshift.npnn", "in.cell": "1.3" })],
      "in-more-deep-unsure": ["By depth: a keyboard whose second point may be elsewhere", b({ "in.four": run, "in.sure": "no" })],
      "in-more-deep-own": ["By depth on a wired Wooting 60HE+", b({ "in.four": run, "in.own": "1", "in.kinds": "1" })],
      "in-more-deep-wait": ["By depth: waiting", b({ "in.four": run, "in.wait": "1" })],
      "in-more-deep-failed": ["By depth: not confirmed", b({ "in.four": run, "in.bad": "all" })],
      "in-more-deep-set": ["By depth: in use", b({ "in.four": run, "in.jobs": "w=deep4" })] } }; };
  return { on, body, foot, note, scenes };
})();
