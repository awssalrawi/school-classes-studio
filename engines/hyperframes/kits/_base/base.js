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
/* The first spoken word in line `l` that matches `key`, so a picture appears as its word is said (M11). */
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
  if (BOARD) { gsap.utils.toArray(target).forEach(el => chalkWrite(el, t)); return; }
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

/* ---------- Chalkboard theme (VIDEO_CRITERIA E7). Active when #root has class "board". ---------- */
const ROOT = document.getElementById("root"), BOARD = ROOT.classList.contains("board"), WRITES = [];
/* Write an element in chalk: a wipe in its reading direction (Arabic right to left, maths left to right) with the
   chalk stick at the tip. Length follows the text, 0.5 to 1.5 s. Anything due in the first 0.4 s is there on frame 0. */
function chalkWrite(el, t) {
  if (t < 0.4) { tl.set(el, { opacity: 1, y: 0 }, 0); return; }
  /* A step made of a formula and a note is written part by part, so the formula still runs left to right. */
  const kids = [...el.children], own = [...el.childNodes].some(x => x.nodeType === 3 && x.data.trim());
  if (!own && kids.some(x => x.classList.contains("math")) && getComputedStyle(el).borderTopStyle === "none") {
    tl.set(el, { opacity: 1, y: 0 }, 0);
    kids.forEach(x => { chalkWrite(x, t); const w = WRITES[WRITES.length - 1]; if (w && w.el === x) t += w.dur; });
    return;
  }
  const n = (el.textContent || "").trim().length;
  const dur = Math.max(0.3, Math.min(1.5, 0.35 + 0.045 * n, D - t - 0.2));
  tl.set(el, { opacity: 1, y: 0 }, 0); el.style.clipPath = "inset(0 100% 0 0)";
  WRITES.push({ el, t, dur, rtl: getComputedStyle(el).direction === "rtl" && !el.classList.contains("math") });
}
function chalkSetup() {
  const W = 1920, H = 1080, c = document.createElement("canvas"); c.id = "board"; c.width = W; c.height = H;
  ROOT.insertBefore(c, ROOT.firstChild);
  const x = c.getContext("2d"); let seed = 11; const r = () => (seed = (seed * 1664525 + 1013904223) >>> 0) / 4294967296;
  x.fillStyle = "#2f4a3b"; x.fillRect(0, 0, W, H);
  const g = x.createRadialGradient(W * .45, H * .4, 0, W * .5, H * .5, W * .62);
  g.addColorStop(0, "rgba(80,110,90,.25)"); g.addColorStop(1, "rgba(8,18,12,.45)"); x.fillStyle = g; x.fillRect(0, 0, W, H);
  const img = x.getImageData(0, 0, W, H), d = img.data;
  for (let i = 0; i < d.length; i += 4) { const k = (r() - .5) * 14; d[i] += k; d[i + 1] += k; d[i + 2] += k; }
  x.putImageData(img, 0, 0); x.lineCap = "round";
  for (let i = 0; i < 38; i++) { /* eraser swirls left by earlier lessons */
    const cx = r() * W * 1.2 - W * .1, cy = r() * H, len = 160 + r() * 380;
    x.strokeStyle = `rgba(225,235,225,${.015 + r() * .03})`; x.lineWidth = 40 + r() * 90; x.beginPath(); x.moveTo(cx, cy);
    x.quadraticCurveTo(cx + len / 2, cy + (r() - .5) * 160, cx + len, cy + (r() - .5) * 90); x.stroke();
  }
  const side = 34, tray = 66, wood = (x0, y0, w, h, hz) => {
    const gg = hz ? x.createLinearGradient(0, y0, 0, y0 + h) : x.createLinearGradient(x0, 0, x0 + w, 0);
    gg.addColorStop(0, "#8a5a32"); gg.addColorStop(.45, "#6e4424"); gg.addColorStop(1, "#4a2c16"); x.fillStyle = gg; x.fillRect(x0, y0, w, h);
    x.save(); x.beginPath(); x.rect(x0, y0, w, h); x.clip();
    for (let i = 0; i < 46; i++) {
      x.strokeStyle = `rgba(${r() < .5 ? "40,22,10" : "160,110,70"},${.12 + r() * .18})`; x.lineWidth = .6 + r() * 1.6; x.beginPath();
      if (hz) { const yy = y0 + r() * h; x.moveTo(x0, yy); for (let k = 0; k <= 24; k++) x.lineTo(x0 + w * k / 24, yy + Math.sin(k * .7 + i) * 1.5); }
      else { const xx = x0 + r() * w; x.moveTo(xx, y0); for (let k = 0; k <= 24; k++) x.lineTo(xx + Math.sin(k * .7 + i) * 1.5, y0 + h * k / 24); }
      x.stroke();
    }
    x.restore();
  };
  wood(0, 0, W, side, 1); wood(0, 0, side, H, 0); wood(W - side, 0, side, H, 0); wood(0, H - tray, W, tray, 1);
  x.strokeStyle = "rgba(0,0,0,.5)"; x.lineWidth = 7; x.strokeRect(side + 3, side + 3, W - 2 * side - 6, H - side - tray - 6);
  x.fillStyle = "#3d2412"; x.fillRect(side, H - tray, W - 2 * side, 9);
  x.fillStyle = "rgba(235,235,225,.28)"; for (let i = 0; i < 300; i++) x.fillRect(side + r() * (W - 2 * side), H - tray + 9 + r() * 16, 1 + r() * 2.5, 1 + r() * 1.5);
  ["#f1f0e6", "#f2d65c", "#f08fb0", "#8fc6ee", "#f1f0e6"].forEach((col, i) => {
    const sx = W * (.1 + i * .06) + r() * 14, sy = H - tray + 20, len = 46 + r() * 34;
    x.fillStyle = "rgba(0,0,0,.3)"; x.fillRect(sx + 3, sy + 4, len, 12); x.fillStyle = col; x.fillRect(sx, sy, len, 12);
    x.fillStyle = "rgba(255,255,255,.35)"; x.fillRect(sx, sy + 1, len, 3);
  });
  /* Chalk grain: fixed-seed noise punches holes in every stroke and letter, plus a faint dust halo. */
  const defs = document.createElement("div");
  defs.innerHTML = '<svg width="0" height="0" style="position:absolute"><filter id="chalk" x="-5%" y="-5%" width="110%" height="110%">' +
    '<feTurbulence type="fractalNoise" baseFrequency="0.9 0.45" numOctaves="2" seed="7" result="n"/>' +
    '<feColorMatrix in="n" type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 -2.6 1.75" result="holes"/>' +
    '<feTurbulence type="fractalNoise" baseFrequency="0.05" numOctaves="1" seed="3" result="w"/>' +
    '<feDisplacementMap in="SourceGraphic" in2="w" scale="3.5" result="rough"/>' +
    '<feComposite in="rough" in2="holes" operator="in" result="grain"/>' +
    '<feGaussianBlur in="rough" stdDeviation="5" result="halo"/>' +
    '<feComponentTransfer in="halo" result="halo2"><feFuncA type="linear" slope="0.18"/></feComponentTransfer>' +
    '<feMerge><feMergeNode in="halo2"/><feMergeNode in="grain"/><feMergeNode in="grain"/></feMerge></filter></svg>';
  ROOT.appendChild(defs.firstChild);
  const stick = make("div", "", ROOT); stick.id = "chalk-stick";
  /* Every frame: reveal each write up to the playhead and put the stick at its tip. A function property keeps this
     inside the timeline, so it runs on seek (callbacks don't). */
  let now = 0;
  const clock = { clock(v) { if (v === undefined) return now; now = v; chalkFrame(now, stick); } };
  tl.fromTo(clock, { clock: 0 }, { clock: D, duration: D, ease: "none" }, 0);
}
function chalkFrame(T, stick) {
  const R = ROOT.getBoundingClientRect(); let tip = null;
  WRITES.forEach(w => {
    const q = (T - w.t) / w.dur;
    if (q >= 1) { w.el.style.clipPath = ""; return; }
    const e = w.el.getBoundingClientRect(), rg = document.createRange(); rg.selectNodeContents(w.el);
    let b = rg.getBoundingClientRect(); if (!b.width) b = e;
    const k = Math.max(0, q), left = w.rtl ? b.right - b.width * k : b.left, right = w.rtl ? b.right : b.left + b.width * k;
    /* clip in the element's own box (px), padded so ascenders and dots are not cut */
    const pad = 40, sx = e.width / (w.el.offsetWidth || e.width || 1);
    w.el.style.clipPath = q <= 0 ? "inset(0 100% 0 0)" :
      `inset(${-pad}px ${Math.max(-pad, (e.right - right) / sx)}px ${-pad}px ${Math.max(-pad, (left - e.left) / sx)}px)`;
    if (q > 0) tip = [w.rtl ? left : right, b.top + b.height * (0.5 + 0.18 * Math.sin(k * Math.PI * 2 * Math.max(2, b.width / 70))), b.height];
  });
  if (tip) { stick.style.opacity = 1; stick.style.transform = `translate(${tip[0] - R.left}px,${tip[1] - R.top - 10}px) rotate(32deg)`; }
  else stick.style.opacity = 0;
}
if (BOARD) chalkSetup();