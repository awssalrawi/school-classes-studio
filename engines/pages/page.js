// Small, dependency-free page behaviour: maths rendering, MCQ checking, score, saved progress.
(function () {
  "use strict";
  var L = window.PAGE_LABELS || {};
  var KEY = "scs:" + (window.PAGE_ID || location.pathname);
  var saved = {};
  try { saved = JSON.parse(localStorage.getItem(KEY) || "{}"); } catch (e) { saved = {}; }
  function save() { try { localStorage.setItem(KEY, JSON.stringify(saved)); } catch (e) {} }

  // `[[7]]` in a text is the book's own exercise number: shown in a blue box, as in the book.
  var MARK = /\[\[([^\[\]\s]{1,4})\]\]/;
  function box(label) {
    var b = document.createElement("span");
    b.className = "bookno"; b.dir = "ltr"; b.textContent = label;
    return b;
  }
  // A question or answer with several numbers becomes a grid, one numbered part per cell.
  function toParts(p) {
    var bits = p.innerHTML.split(/\[\[([^\[\]\s]{1,4})\]\]/);
    if (bits.length < 5) return false;
    var grid = document.createElement("div");
    grid.className = "parts";
    for (var i = 1; i < bits.length; i += 2) {
      var part = document.createElement("div"), text = document.createElement("div");
      part.className = "part"; text.dir = "auto"; text.innerHTML = bits[i + 1].trim();
      part.appendChild(box(bits[i])); part.appendChild(text); grid.appendChild(part);
    }
    p.innerHTML = bits[0];
    p.after(grid);
    return true;
  }
  if (MARK.test(document.body.textContent)) {
    document.querySelectorAll("[data-question]").forEach(function (q) {
      var num = q.querySelector(".qnum"), prompt = q.querySelector(".prompt");
      // One number: it takes the place of the page's own count, so a question never shows two numbers.
      var only = toParts(prompt) ? null : prompt.innerHTML.match(MARK);
      if (only) { num.replaceWith(box(only[1])); prompt.innerHTML = prompt.innerHTML.replace(MARK, "").trim(); }
      else num.remove();
      toParts(q.querySelector(".answer"));
    });
    var walk = document.createTreeWalker(document.querySelector(".page"), NodeFilter.SHOW_TEXT), found = [];
    while (walk.nextNode()) if (MARK.test(walk.currentNode.data)) found.push(walk.currentNode);
    found.forEach(function (n) {
      var out = document.createDocumentFragment();
      n.data.split(/\[\[([^\[\]\s]{1,4})\]\]/).forEach(function (t, i) { out.appendChild(i % 2 ? box(t) : document.createTextNode(t)); });
      n.replaceWith(out);
    });
  }

  if (window.renderMathInElement) {
    window.renderMathInElement(document.body, {
      delimiters: [
        { left: "$$", right: "$$", display: true },
        { left: "$", right: "$", display: false }
      ],
      throwOnError: false
    });
  }

  var questions = Array.prototype.slice.call(document.querySelectorAll("[data-question][data-kind='mcq']"));
  var scoreBox = document.querySelector("[data-score]");
  function updateScore() {
    if (!scoreBox || !questions.length) return;
    var right = questions.filter(function (q) { return saved[q.id] === "ok"; }).length;
    scoreBox.hidden = false;
    scoreBox.querySelector("[data-score-text]").textContent =
      (L.score || "") + " " + right + " " + (L.of || "/") + " " + questions.length;
  }

  questions.forEach(function (q) {
    var answer = (q.getAttribute("data-answer") || "").trim();
    var fb = q.querySelector("[data-feedback]");
    q.querySelectorAll(".choice").forEach(function (btn) {
      btn.addEventListener("click", function () {
        var ok = (btn.getAttribute("data-choice") || "").trim() === answer;
        q.querySelectorAll(".choice").forEach(function (b) { b.classList.remove("wrong"); });
        btn.classList.add(ok ? "correct" : "wrong");
        if (fb) { fb.textContent = ok ? L.correct : L.wrong; fb.className = "feedback " + (ok ? "ok" : "no"); }
        if (ok || saved[q.id] !== "ok") { saved[q.id] = ok ? "ok" : "tried"; save(); }
        updateScore();
      });
      if (saved[q.id] === "ok" && (btn.getAttribute("data-choice") || "").trim() === answer) btn.classList.add("correct");
    });
  });
  updateScore();

  window.addEventListener("beforeprint", function () {
    document.querySelectorAll(".kind-lesson details").forEach(function (d) { d.open = true; });
  });
})();
