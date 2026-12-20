/* Shared helpers for every kit scene. Edit here, then run: python3 engines/hyperframes/kits/sync_base.py */
const S = window.SCENE, D = S.duration, SL = S.slots;
const tl = gsap.timeline({ paused: true });
/* Local time (s) of a line id; f = 0 start, 1 end. Unknown ids fall back to `dflt`. Always leaves 0.3 s before the end. */
function at(id, f, dflt) {
  const [line, word] = String(id || "").split(":");
  const l = S.timing.find(x => x.id === line);
  let t = l ? (l.start - S.start) + (f || 0) * (l.end - l.start) : (dflt === undefined ? 0 : dflt);
  const w = l && word ? said(l, word) : null;
  if (w) t = w.start - S.start - 0.1;
  return Math.min(Math.max(0, t), Math.max(0, D - 0.3));
}
/* Arabic without short vowels, with the forms of alef, ya and ta marbuta merged (same as the runner). */
function plain(s) {
  return String(s).replace(/[\u064B-\u0652\u0670\u0640]/g, "").replace(/[أإآٱ]/g, "ا").replace(/[ىئ]/g, "ي")
    .replace(/ة/g, "ه").replace(/ؤ/g, "و").replace(/[^\p{L}\p{N}]/gu, "");
}
/* The first spoken word in line `l` that matches `key`, so a picture appears as its word is said (M10). */
function said(l, key) {
  const full = plain(key), cut = full.replace(/^(و|ف)?(ال|ب|ل|ك)?/, ""), k = cut.length >= 3 ? cut : full;
  if (k.length < 2 || !l.words) return null;
  return l.words.find(w => plain(w.text).includes(k)) || null;
}
/* Start time of the n-th line in this scene (0-based), for slots without explicit ids. */
function nth(n) { const l = S.timing[Math.min(n, S.timing.length - 1)]; return l ? at(l.id) : 0; }
/* Fill an element with plain text where $...$ parts become KaTeX. Never uses innerHTML for content. */
function rich(el, text) {
  el.textContent = "";
  String(text == null ? "" : text).split(/(\$[^$]+\$)/).forEach(part => {
    if (part.length > 2 && part[0] === "$" && part[part.length - 1] === "$") {
      const span = document.createElement("span"); span.className = "math";
      katex.render(part.slice(1, -1), span, { throwOnError: false, output: "html" });
      el.appendChild(span);
    } else if (part) el.appendChild(document.createTextNode(part));
  });
  return el;
}
function tex(el, src, display) { katex.render(String(src), el, { throwOnError: false, displayMode: !!display, output: "html" }); el.classList.add("math"); return el; }
function make(tag, cls, parent) { const e = document.createElement(tag); if (cls) e.className = cls; if (parent) parent.appendChild(e); return e; }
/* Calm entrance (E6): fade and rise, 0.5 s. Anything due in the first 0.4 s is already there on frame 0 (M8: no empty frames). */
function enter(target, t, dy) {
  if (t < 0.4) { tl.set(target, { opacity: 1, y: 0 }, 0); return; }
  tl.fromTo(target, { opacity: 0, y: dy === undefined ? 24 : dy }, { opacity: 1, y: 0, duration: 0.5, ease: "power2.out" }, t);
}
/* Time of `text` in line `id`: its first word of 2+ letters when the voice says it, else `f` into the line. */
function cue(id, text, f) {
  if (String(id).includes(":")) return at(id);
  const l = S.timing.find(x => x.id === id), first = String(text || "").replace(/\$[^$]*\$/g, " ").split(/\s+/).find(x => plain(x).length >= 2);
  const w = l && first ? said(l, first) : null;
  return w ? Math.min(Math.max(0, w.start - S.start - 0.1), Math.max(0, D - 0.3)) : at(id, f);
}
/* Reveal times for a list with optional `at` line ids. Items that share a line are spread over it, and with
   `first` the first item is on screen from frame 0, so a scene never opens empty. */
function when(items, first) {
  const times = items.map((s, i) => {
    if (!s.at) return nth(i);
    if (s.at.includes(":")) return at(s.at);
    const same = items.filter(x => x.at === s.at), k = same.indexOf(s);
    // Items that share a line appear on their own word when the voice says it, else spread in order.
    const l = S.timing.find(x => x.id === s.at), key = s.say || s.caption || s.label || s.text || s.note;
    const w = same.length > 1 && l && key ? said(l, key.split(/\s+/).sort((a, b) => b.length - a.length)[0]) : null;
    if (w) return Math.min(Math.max(0, w.start - S.start - 0.1), Math.max(0, D - 0.3));
    return at(s.at, same.length > 1 ? 0.05 + 0.85 * k / same.length : 0.05);
  });
  if (first) times[0] = 0;
  return times;
}
function colour(name) { return getComputedStyle(document.getElementById("root")).getPropertyValue("--" + name).trim(); }
function mark(target, t) { tl.fromTo(target, { color: "inherit", scale: 1 }, { color: "var(--accent, var(--primary))", scale: 1.06, duration: 0.4, ease: "power2.out" }, t); }
