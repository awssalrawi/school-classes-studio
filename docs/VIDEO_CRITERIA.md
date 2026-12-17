# Video Criteria (v1, 2026-12-17)

The standard every lesson video and practice file must meet. The `criteria-reviewer` agent checks each rule by its ID. When the user gives feedback, add it to the log at the bottom, turn it into a rule (new ID or edited rule), and bump the version. Never delete a rule silently: mark it `retired` with the date.

## A. Length and pace
- **A1** Total length ≤ 240 s (4:00). Target 150–210 s.
- **A2** Arabic narration at about 100 words per minute (≈ 250–350 words); English at about 130 wpm (≈ 330–450 words).
- **A3** One video teaches **one idea** from its book pages. If the pages hold more, the curriculum plan must split them.

## B. Structure
- **B1** Hook in the first 5 s: a question, a surprising fact, a real-life example or a short puzzle tied to the lesson. No logo or slow title first.
- **B2** Then: what you will learn (one sentence) → explanation in small steps → one worked example → a 2–3 line recap → one quick check question the student answers in their head.
- **B3** A visual change at least every 8–12 s; a new beat (example, reveal, question) every 30–40 s.
- **B4** End card (≤ 4 s): lesson title, grade and subject, "next lesson" title.

## C. Accuracy
- **C1** Every fact, formula, definition, date and example comes from the item's book pages (`context.json`). The script lists the page for each fact.
- **C2** Use the book's terms and notation exactly (symbols, units, spelling of names). Arabic subjects follow the book's vocalisation where it gives it.
- **C3** If the book has an error or is unclear, do not "fix" it in the video. Flag it in `criteria-check.json` for the user.
- **C4** Never add content from later lessons, except a one-line "you will see this later".

## D. Language and voice
- **D1** Narration language: Arabic (Modern Standard Arabic, clear and friendly for teenagers) for every subject except English, which is narrated in English with key words also shown in Arabic when useful.
- **D2** Speak to the student as "you". Short sentences. No slang.
- **D3** Numbers, formulas and symbols are written for TTS in words in the `tts` field, and shown exactly as the book writes them on screen.
- **D4** On-screen text ≤ 6 words per card; captions on by default; Arabic is right-to-left and shaped correctly (always HTML overlay).

## E. Visual
- **E1** **2D by default** (HyperFrames): clean flat motion graphics, diagrams that build step by step, kinetic text, highlighted book figures re-drawn (never screenshots of the book).
- **E2** **3D only when depth explains the idea**: physics theory (forces in space, fields, optics, motion paths), biology (cells, bacteria, viruses, organs), chemistry (molecules, crystal structures), earth/space science. At most 40 % of a video's length is 3D. The route must give the reason per 3D scene.
- **E3** AI-generated video clips (when the provider is enabled) only for short real-world b-roll (≤ 6 s each, ≤ 20 % of the video), never for diagrams, text, formulas or anything that must be exact.
- **E4** Brand: blue primary palette from `common/brand/brand.json`, one accent per subject, white or very light backgrounds for diagrams, high contrast (WCAG AA for text).
- **E5** 1920×1080, 30 fps, safe margins 5 %. No text in the bottom 12 % except captions.
- **E6** Motion is calm and purposeful: no idle wobble, no flashing, transitions ≤ 0.6 s.

## F. Sound
- **F1** Narration −16 LUFS integrated, peaks ≤ −1 dBTP. Music bed ≥ 18 dB under narration, or none.
- **F2** Soft SFX only on reveals; never over narration words.

## G. Practice files
- **G1** One practice file per part (or as the plan says), 8–15 questions, mixed: multiple choice, fill-in, short answer, and for maths/science at least 3 problems with worked solutions.
- **G2** Questions only from the part's book pages and videos. Answers at the end, with the book page for each.
- **G3** Same language rule as D1. Arabic files are RTL.

## H. Quality gate (automatic, before publish)
- **H1** ffprobe: duration ≤ 240 s, 1080p, audio present, no silent gap > 2 s.
- **H2** Contact sheet (1 frame / 10 s) checked by `criteria-reviewer` for text overflow, unshaped Arabic, empty frames and wrong colours.
- **H3** A failed gate triggers one automatic fix; a second failure marks the item `needs_review` and the class moves on the next night.

---

## Feedback log
Newest first. Format: `date · item · what the user said · rule added or changed`.

- 2026-12-17 · — · Initial criteria from the project brief (≤ 4 min, mostly 2D, 3D for physics theory and biology) · v1
