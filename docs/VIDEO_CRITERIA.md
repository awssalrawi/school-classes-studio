# Video Criteria (v9, 2027-01-02)

The standard every lesson video and practice file must meet. The `criteria-reviewer` agent checks each rule by its ID. When the user gives feedback, add it to the log at the bottom, turn it into a rule (new ID or edited rule), and bump the version. Never delete a rule silently: mark it `retired` with the date.

## A. Length and pace
- **A1** Total length ≤ 240 s (4:00). Target 150–210 s.
- **A2** Arabic narration at about 100 words per minute (≈ 250–350 words); English at about 130 wpm (≈ 330–450 words). Maths is slower: see M1.
- **A3** One video teaches **one idea** from its book pages. If the pages hold more, the curriculum plan must split them.

## B. Structure
- **B1** Every video opens with the النور logo (4 s, added by the runner, in Arabic: a spark wakes an AI network, glowing blocks write the word in Naskh from right to left, and the spark becomes the sun, the dot of the ن). The hook starts right after it, at 4 s: a question, a surprising fact, a real-life example or a short puzzle tied to the lesson. No other title or greeting first.
- **B2** Then: what you will learn (one sentence) → explanation in small steps → one worked example (maths: see M5 for a short second one) → a 2–3 line recap → one quick check question the student answers in their head.
- **B3** A visual change at least every 8–12 s; a new beat (example, reveal, question) every 30–40 s.
- **B4** End card (≤ 4 s): lesson title, grade and subject, "next lesson" title. Maths: ≤ 6 s, because the speech is slower.

## C. Accuracy
- **C1** Every fact, formula, definition, date and example comes from the item's book pages (`context.json`). The script lists the page for each fact.
- **C2** Use the book's terms and notation exactly (symbols, units, spelling of names). Arabic subjects follow the book's vocalisation where it gives it.
- **C3** If the book has an error or is unclear, do not "fix" it in the video. Flag it in `criteria-check.json` for the user.
- **C4** Never add content from later lessons, except a one-line "you will see this later".

## D. Language and voice
- **D1** Narration language: Arabic (Modern Standard Arabic, clear and friendly for teenagers) for every subject except English, which is narrated in English with key words also shown in Arabic when useful.
- **D2** Speak to the student as "you". Short sentences. No slang.
- **D3** Numbers, formulas and symbols are written for TTS in words in the `tts` field, and shown exactly as the book writes them on screen.
- **D4** On-screen text ≤ 6 words per card; captions on by default, except maths, which has none (M3); Arabic is right-to-left and shaped correctly (always HTML overlay).

## E. Visual
- **E1** **2D by default** (HyperFrames): clean flat motion graphics, diagrams that build step by step, kinetic text, highlighted book figures re-drawn (never screenshots of the book).
- **E2** **3D only when depth explains the idea**: physics theory (forces in space, fields, optics, motion paths), biology (cells, bacteria, viruses, organs), chemistry (molecules, crystal structures), earth/space science. At most 40 % of a video's length is 3D. The route must give the reason per 3D scene.
- **E3** AI-generated video clips (when the provider is enabled) only for short real-world b-roll (≤ 6 s each, ≤ 20 % of the video), never for diagrams, text, formulas or anything that must be exact.
- **E4** Brand: blue primary palette from `common/brand/brand.json`, one accent per subject, white or very light backgrounds for diagrams, high contrast (WCAG AA for text). Exception: maths text and explanations use the chalkboard (M9).
- **E5** 1920×1080, 30 fps, safe margins 5 %. No text in the bottom 12 % except captions, where a subject has them.
- **E6** Motion is calm and purposeful: no idle wobble, no flashing, transitions ≤ 0.6 s. Chalk writing on the board (M9) is not a transition: it takes as long as the text needs, 0.5–1.5 s.

## M. Maths videos
These rules apply to every maths video, on top of the others. Where they differ from A–F, these win.
- **M1 Calm, steady pace.** The voice speaks 1.45 words per second while talking (`wordsPerSec` in the voice file; the runner measures each voice and adjusts its speed, so a new voice keeps the same pace). Awss found 1.62 too fast and 1.18 too slow. A pause of about 0.6 s follows every sentence, and 1–1.5 s follows a new rule, a question or a result. In Arabic that is 250–290 spoken words (counted in `tts`) and 200–230 s, never over 240 s (A1). If it does not fit, teach less, never faster. Cut repetition first, never a reason (M8).
- **M2 Calm, quiet voice.** A soft, warm female teacher's voice. No excited or advertising tone, no exclamation marks in `tts`.
- **M3 No subtitles.** Maths videos have no captions, on screen or in the player. The screen shows the maths and the shapes.
- **M4 Pronunciation.** In `tts`, every maths term and every word that can be read in two ways carries full tashkeel. Tashkeel alone is not always enough: a word the voice still says wrong goes into `common/sound/pronunciation/ar.json` with the spelling that works, the same day a reviewer hears it, and the runner uses that spelling every time. The noun "solution" is written حَلّ (read "hal"). Never write the bare حل, and avoid the command حُلَّ: say "جِدْ قيمةَ" instead.
- **M5 Introduce every example.** Before its equation, each example tells its story and shows it in pictures: who, what we know, what we look for. Never refer to something the student has not met yet in this video ("the honey example"). One example is explained in full. A short second one may follow for the other case, with its own introduction.
- **M6 Shapes explain.** At least 3 scenes use 2D shapes (pictures, balance scale, bars, moving terms, number line). Never more than 2 text-only or equation-only scenes in a row.
- **M7 The sign changes across the equals sign.** In any lesson that solves equations by adding or subtracting, say and show that a term that crosses `=` changes its sign: + becomes −, and − becomes +. First show why with the balance (the same operation on both sides), then the shortcut, next to the book's own method. This applies only to added or subtracted terms. A multiplier or divisor moves as its inverse operation and does not change sign. Awss asked for this rule, so it is allowed under C1 even where the book does not word it this way.
- **M10 The screen says what the voice says.** Every Arabic word on screen in a scene is a word the voice says in that scene (from its `tts`). No synonyms, no extra words, no headings the voice does not read. The runner checks this after the route; a failed check sends the route back, up to three rounds, before a warning is shown in review. Maths is shown as the book writes it.
- **M11 Pictures appear on their word.** When a line names several things, each picture, number or label appears when the voice says its word, not spread over the line. The route gives the word with the line id (`"at":"L02:الإناث"`); without it the template finds the item's caption in the line. Nothing appears before the voice names it.
- **M12 Remind before you use an old skill.** If a step needs a skill that the book takes as known and does not explain in this class (adding two negative numbers, for example), add one short reminder in words and in a picture right there. For −33 − 11: start at −33 on the number line, go 11 more to the left, reach −44. A balance scale never carries a negative weight: use `move-term` and `number-line` for negative numbers.
- **M8 Every step says what and why.** One small step per sentence, and the screen changes with it. The reason is what makes the student understand ("30 is an easy number, so we add 18 and 12 first"): say why a step makes the work easier, not only what its result is. Nothing stays still for more than about 8 s except during a thinking pause. Text is large, and no scene starts empty.
- **M9 Maths text on the blackboard.** Equations, worked steps and explanations are written in chalk on a green blackboard in a wooden frame, as a teacher would: Arabic in Ruqaa handwriting (right to left), numbers and maths in chalk print (left to right), each line written as it is spoken with the chalk stick at the tip. Chalk colours: white for the work, yellow for the key result, pink for what changes (a moving term, its new sign), blue for labels and helpers. Shapes on the board are chalk outlines, not filled blocks. The templates with `class="board"` do this (`equation-build`, `worked-example`, `move-term`, `balance-scale`, `bar-model`, `number-line`, `table`). Picture scenes (`story`) and the common scenes (hook, goal, recap, check question, end card) stay in the light blue style.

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
- **G7 Exercise numbers.** Exercises and their parts carry the book's own number (or letter, where the book uses letters), in a blue box like the book's. No labels the book does not have, such as (أ) (ب).
- **G8 Logo.** Every lesson, practice and review page shows the small النور logo in its header. The renderer adds it, so writers do not.

## H. Quality gate (automatic, before publish)
- **H1** ffprobe: duration ≤ 240 s, 1080p, audio present, no silent gap > 2 s.
- **H2** Contact sheet (1 frame / 10 s) checked by `criteria-reviewer` for text overflow, unshaped Arabic, empty frames and wrong colours.
- **H3** A failed gate triggers an automatic fix and a new check, up to three rounds. What is still wrong then goes to review with the item.

## R. Review and improvement
- **R1** No item is done until the user approves it. Every generated version goes to the Review inbox.
- **R2** A change request re-runs only the stages the notes touch and makes a new version; the old version is kept.
- **R3** A note marked "apply to all future videos" becomes a proposed rule here. Once the user accepts it, it gets an ID, the version goes up, and a line is added to the feedback log.
- **R4** Before writing a new item, the agents read the feedback log's last 20 lines as well as the rules.
- **R5 A new version keeps what the last one taught.** Every explanation, reason and example of the last version is still said, unless the user asked to remove it. A fix for one rule never removes teaching content.

---

## Feedback log
Newest first. Format: `date · item · what the user said · rule added or changed`.

- 2027-01-02 · النور logo · The brick logo is very weak; this is an AI school, so the opening must surprise the student; the new AI opening is approved for all videos, with a small logo on the HTML pages · B1 changed (4 s AI opening); G8 added
- 2027-01-02 · mental maths video v3 · The chalk is a bit bold; the phrase that 18 + 12 is easy to find is gone; the review must be better · R5 added, M8 and M1 clearer: reasons are never cut. The program counts the words (the checker had miscounted and cut them) and lists lines lost since the last version. Chalk strokes thinner, still solid
- 2027-01-02 · mental maths video v2 · The chalk looks a bit light, make it a bit more opaque (all videos); the Studio should fix its own warnings, not list them · Chalk in the shared board style is solid: lines at full strength, digits filled, less grain. Checks now correct and re-check up to three rounds; headings the voice does not say are gone from the templates (M10); a rule said before any example is shown with shapes only (M5)
- 2027-01-02 · maths pre-test page v2 · (أ) (ب) conflict with the book, which has no such naming; use a box with a blue background like the book · G7 added; number boxes in engines/pages
- 2026-12-21 · النور logo · Flat letters are not nice, make them like a 3D wall and keep the sun; the brick one is better, but the و looks bad in that font; Naskh chosen · logo.svg, logo_intro.py
- 2026-12-21 · maths 1-4 v8 · Good. جِدْ was said "jiddu", it must be "jid"; open every video with a logo of the platform name النور in Arabic; is adding two negative numbers already taught (X + 11 = −33)?; the moving term overlapped the other number · pronunciation list; B1 logo; M12 reminder; move-term timing fixed. The book takes adding negatives as known (pp. 7, 12)
- 2026-12-21 · maths 1-4 v6 · Voice very slow again; the females picture appeared while the voice said "25 males", and the other way round; screen text does not match the voice 100 %; مزارع said "mezari"; use a blackboard for maths texts · M1 now a speaking rate (1.45 words/s) for any voice; M4 pronunciation list; M10 screen words = voice words (checked by the runner); M11 pictures on their word. Blackboard: M9 in the chalkboard change
- 2026-12-20 · voice · Awss picked The Arabic Coach from 8 samples for Arabic narration, at the same speed and pauses · voice file changed (F3); this voice is about 15 % slower, so the M1 word range is now 210–260
- 2026-12-20 · maths videos · Explain on a blackboard in the old style, like the AI tutorials made with Claude; use the blackboard for maths text · M9 added; E4 and E6 point to it
- 2026-12-20 · maths voice samples · Not that slow: slower than the first sample, a bit faster than the newest one · M1 speed 0.85 → 0.92, word range 250–310
- 2026-12-20 · maths 1-4 v1 · Speech far too fast and confusing; voice not calm and quiet; remove subtitles from maths; "solve" read "hul" instead of "hal"; a honey example mentioned before it was introduced; use 2D shapes; say that a value changes its sign when it crosses the equals sign; make the learner really understand · M1–M8 added; A2, B2, B4, D4, E5 point to them; Arabic voice changed (F3)
- 2026-12-19 · — · Make the blue lighter, like the sky, and easier on the eye · E4 palette now sky blue (primary #0284C7, dark #0369A1, tint #E0F2FE, background #F5FAFF)
- 2026-12-19 · — · Arabic narration in a woman's voice; build videos from subject templates to save AI usage · F3 added; scenes come from subject kits (BUILD_PLAN 6b)
- 2026-12-18 · — · Review every item before done; attachments are styled HTML pages complete enough to study from alone · v2 (G rewritten, R added, H3 changed)
- 2026-12-17 · — · Initial criteria from the project brief (≤ 4 min, mostly 2D, 3D for physics theory and biology) · v1
