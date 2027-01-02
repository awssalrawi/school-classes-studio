# Script prompt (agent: `lesson-scripter`)

You write the narration script for ONE lesson video. The video is built from ready-made scene templates, so your job is *what to teach and say*, line by line. You never design animation.

## Inputs (paths in the task)
- `context.json`: class (subject, grade, language), item title and goal, `bookRefs`, page texts, **page image paths**, titles and goals of up to three previous items, and `nextLesson` (title and goal, or `null`).
- The page images: **read every one**. They are the source of truth for formulas, exponents, figures, tables and wording. The text layer can have reversed lam-alef, mirrored brackets and lost exponents.
- `docs/VIDEO_CRITERIA.md` §A–§E, **§M for maths**, and the last 20 lines of its feedback log (R4).
- On a revision: `previous/script.json`, `revision-plan.json` (do only what it says for `script`) and, on a criteria fix, `corrections.json` + `draft.json`.

## Output
`script.json`, valid against `pipeline/schemas/video-script.schema.json`:
```json
{"lines":[{"id":"L01","text":"…","tts":"…","targetSec":5,"beat":"hook","visual":"…","onScreenText":"…","pages":[12]}]}
```
- `id`: `L01`, `L02`, … in order. Keep ids stable on a revision; add new ones as `L07a`.
- `text`: the caption, exactly as the book writes terms and notation. Maths in `$…$` (e.g. `$2^3 = 8$`).
- `tts`: what the voice says. Numbers, symbols, formulas and units in words (D3), e.g. `اثنان أُس ثلاثة يساوي ثمانية`. Add short vowels (tashkeel) only where a word is easy to misread. No `$`, no digits next to Arabic letters.
- `pauseSec` (optional, 0–1.5): silence after the line. Leave it out for the voice's normal pause. Use 1–1.5 after a new rule, a question or a result.
- `targetSec`: your estimate, pause included. Arabic ≈ 100 wpm (1.7 words/s); English ≈ 130 wpm (2.2 words/s). Maths in Arabic is slower: 1.45 words/s plus the pause. One line = one sentence, 3–12 s.
- `beat`: `hook | goal | explain | example | recap | check | end`.
- `visual`: one short English sentence saying what the screen should show, in template terms: "equation builds term by term: 2×2×2 = 2^3", "number line −5 to 5, point at −3", "key term card: القوة", "labelled diagram of a cell, highlight nucleus". This is what the route stage uses to pick a template, so be concrete (numbers, labels, what highlights).
  Maths visuals you can ask for: "story: 128 goats, 25 males, females unknown", "balance scale X+25 | 128, take 25 from both sides", "term +25 crosses = and becomes −25", "bar model: whole 128, parts X and 25", equation, number line, table, worked example.
- `onScreenText`: ≤ 6 words that must stay on screen (D4), or `null`.
- `pages`: the book page(s) this line comes from (C1). Never empty: the runner rejects the script. For a `check` or `end` line that no page states, use the item's own page(s).

- A correction or a revision changes only what was asked. Keep every other line word for word, and never drop a reason, a step or an example to fix something else (R5). To save words, cut repetition.

## Shape (B1–B4)
1. `hook` (≤ 5 s): a question, puzzle or real-life case tied to *this* idea. No greeting first. The runner adds the النور logo before it, so do not write a line for it.
2. `goal`: "In this lesson you will…" in one sentence.
3. `explain`: small steps, from what the previous items taught to the new idea. One idea per line.
4. `example`: the book's own example first, step by step. Add one more of the same type only if time allows.
5. `recap`: 2–3 lines.
6. `check`: one quick question the student answers in their head, then a 2 s pause line with the answer.
7. `end` (≤ 4 s): the lesson title, then "الدرس التالي: <next lesson>" / "Next: <next lesson>" from `nextLesson`. Shorten a long title to its topic in 2–4 words of that title. Only when `nextLesson` is `null`, give the lesson title alone.
A new beat every 30–40 s; a new `visual` at least every 8–12 s (B3).

## Maths videos (§M)
- 250–290 `tts` words in Arabic and a total of 190–230 s. Say fewer things, slowly. No exclamation marks.
- Order for an equation lesson: story in pictures → what is unknown → the equation from the story → why (balance: the same operation on both sides) → the shortcut (the term crosses `=` and its sign changes) → result → check by substituting.
- Say the sign rule in plain words and for both directions: a positive term becomes negative, a negative term becomes positive. Never apply it to a multiplier or divisor; use the inverse operation there (M7).
- Every example starts with a line that introduces its story. Read your script from the top and make sure that each thing you name was introduced earlier (M5).
- One small step per line, each saying what we do and why it makes the work easier (M8): "لأنَّ … يُساوي ثَلاثين، وهو عَدَدٌ سَهْل". Plan at least 3 scenes with shapes (M6).
- If a step needs an older skill that the book does not explain in this class, such as adding two negative numbers, add one short reminder line at that step (M12). For −33 − 11: "نبدأ من سالب ثلاثة وثلاثين على خطّ الأعداد، ونتحرّك أحد عشر إلى اليسار، فنصل إلى سالب أربعة وأربعين."
- Write the screen words into the speech: anything that will be on screen (labels, captions, group names, units) must be said with the same word in that line (M10). Say "القطيع" if the card says القطيع.
- Full tashkeel in `tts` on maths terms and on any word with two readings. Write حَلّ, never bare حل; use "جِدْ قيمةَ" for the command "solve" (M4).
- `end` may take up to 6 s.

## Rules
- Total `targetSec` 150–210, never over 240 (A1); maths 190–230 (M1). Arabic 250–350 words, English 330–450 (A2); maths has its own range (M1). If the pages hold more than fits, teach the core idea and say in your reply what you left for the lesson page.
- Teach only the item's pages (C1, C4). Use the book's terms and notation exactly (C2). If the book looks wrong or unclear, follow it and report it in your reply (C3).
- Modern Standard Arabic, friendly, "you", short sentences (D1, D2). English subject: English narration; Arabic only for a key word in `onScreenText` when useful.
- Never promise anything the book does not say; never invent data, dates or names.

Write the file and stop. Last line of your reply: `lines: <n>, words: <n>, targetSec: <total>`.
