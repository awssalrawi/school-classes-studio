// Small, dependency-free page behaviour: maths rendering, MCQ checking, score, saved progress.
(function () {
  "use strict";
  var L = window.PAGE_LABELS || {};
  var KEY = "scs:" + (window.PAGE_ID || location.pathname);
  var saved = {};
  try { saved = JSON.parse(localStorage.getItem(KEY) || "{}"); } catch (e) { saved = {}; }
  function save() { try { localStorage.setItem(KEY, JSON.stringify(saved)); } catch (e) {} }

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
