/* Shared helpers for every kit scene. Edit here, then run: python3 engines/hyperframes/kits/sync_base.py */
const S = window.SCENE, D = S.duration, SL = S.slots;
const tl = gsap.timeline({ paused: true });
/* Local time (s) of a line id; f = 0 start, 1 end. Unknown ids fall back to `dflt`. Always leaves 0.3 s before the end. */
function at(id, f, dflt) {
  const l = S.timing.find(x => x.id === id);
  const t = l ? (l.start - S.start) + (f || 0) * (l.end - l.start) : (dflt === undefined ? 0 : dflt);
  return Math.min(Math.max(0, t), Math.max(0, D - 0.3));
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
/* Calm entrance (E6): fade and rise, 0.5 s. */
function enter(target, t, dy) { tl.fromTo(target, { opacity: 0, y: dy === undefined ? 24 : dy }, { opacity: 1, y: 0, duration: 0.5, ease: "power2.out" }, t); }
function mark(target, t) { tl.fromTo(target, { color: "inherit", scale: 1 }, { color: "var(--accent, var(--primary))", scale: 1.06, duration: 0.4, ease: "power2.out" }, t); }
