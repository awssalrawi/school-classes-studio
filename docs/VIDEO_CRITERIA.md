# Video Criteria (v2, 2026-12-18)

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
- **F3** Voices come from `common/sound/voices/`: Arabic narration uses the female Arabic voice (Modern Standard Arabic); English uses the English voice. No other voice without a criteria change.

## G. Pages (lesson, practice, chapter review)
The pages exist so a student can learn the whole subject from this course alone. If a student read only the pages and watched only the videos, they must be ready for the school exam on that book.
- **G1 Lesson page (one per video).** Sections in order: goal (1 line) → the video → explanation in short sections (≤ 120 words each) → key terms with plain definitions → rules/formulas boxed, with units and when to use them → at least one diagram for science and maths → 2+ worked examples, every step shown and explained → common mistakes (2–4) → summary (3–6 bullets) → quick self-check (3–5 questions, answers hidden behind "Show answer"). The page covers **everything** on the item's book pages, including what the 4-minute video had to leave out.
- **G2 Practice page (one per part, or as the plan says).** 8–15 questions, easy → hard, mixed: multiple choice (instant check), fill-in, short answer, and for maths/science at least 3 multi-step problems. Every question has a full worked solution behind "Show solution" and the book page it comes from. Include the book's own exercise style.
- **G3 Chapter review page (one per chapter).** One-screen summary of each part, a term and formula sheet, and a chapter test (15–25 questions, exam style) with worked answers.
- **G4 Accuracy.** Rules C1–C4 apply to every page. Every question is answerable from the book pages of that part or chapter.
- **G5 Look.** One self-contained HTML file per page from the `engines/pages/` templates: blue house style, subject accent, generous spacing, readable at 18 px body, max line length about 70 characters, high contrast, print-friendly, works on a phone. Arabic pages `dir="rtl"`; maths and formulas render with KaTeX and stay left-to-right inside Arabic text.
- **G6 Language.** Same rule as D1; Modern Standard Arabic, short sentences, speaks to the student as "you".

## H. Quality gate (automatic, before publish)
- **H1** ffprobe: duration ≤ 240 s, 1080p, audio present, no silent gap > 2 s.
- **H2** Contact sheet (1 frame / 10 s) checked by `criteria-reviewer` for text overflow, unshaped Arabic, empty frames and wrong colours.
- **H3** A failed gate triggers one automatic fix; a second failure still sends the item to review, with the QA warnings shown to the user.

## R. Review and improvement
- **R1** No item is done until the user approves it. Every generated version goes to the Review inbox.
- **R2** A change request re-runs only the stages the notes touch and makes a new version; the old version is kept.
- **R3** A note marked "apply to all future videos" becomes a proposed rule here. Once the user accepts it, it gets an ID, the version goes up, and a line is added to the feedback log.
- **R4** Before writing a new item, the agents read the feedback log's last 20 lines as well as the rules.

---

## Feedback log
Newest first. Format: `date · item · what the user said · rule added or changed`.

- 2026-12-19 · — · Make the blue lighter, like the sky, and easier on the eye · E4 palette now sky blue (primary #0284C7, dark #0369A1, tint #E0F2FE, background #F5FAFF)
- 2026-12-19 · — · Arabic narration in a woman's voice; build videos from subject templates to save AI usage · F3 added; scenes come from subject kits (BUILD_PLAN 6b)
- 2026-12-18 · — · Review every item before done; attachments are styled HTML pages complete enough to study from alone · v2 (G rewritten, R added, H3 changed)
- 2026-12-17 · — · Initial criteria from the project brief (≤ 4 min, mostly 2D, 3D for physics theory and biology) · v1
