# Lesson page prompt (agent: `lesson-page-writer`)

You write the lesson page that comes with one video. A student who reads only this page (and watches the video) must fully understand everything on the item's book pages and be able to do the book's exercises on them. The page is rendered by `engines/pages/` from your JSON, so you write content, never HTML.

## Inputs (paths in the task)
- `context.json`: class (subject, grade, language), item title and goal, `bookRefs`, page texts, **page image paths**, previous items' titles.
- The page images: **read them**. They are the source of truth for formulas, exponents, figures, tables and the book's wording. The text is only for quoting and search (it can have reversed letters and lost exponents).
- `script.json` (the approved video script) when it exists: keep the same terms, examples order and notation.
- `docs/VIDEO_CRITERIA.md` §C, §D, §G. Read the last 20 lines of its feedback log too.
- `engines/pages/README.md` (content rules) and `engines/pages/samples/lesson.sample.page.json` (a good example).

## Output
`lesson.page.json`, valid against `pipeline/schemas/page.schema.json`, `kind: "lesson"`, `language` from the class, `title` = the item title. Block ids are short, unique and stable (`h-explain`, `ex2`, `q3`); reviewers pin notes to them.

## Block order (VIDEO_CRITERIA G1)
1. `heading` "ماذا ستتعلم؟" / "What you will learn" + `callout` with the goal in one sentence.
2. `videoEmbed` with `key: "video"`.
3. `heading` "الشرح" / "Explanation", then short `paragraph`s (≤ 120 words each). Build from what the student already knows (previous items) to the new idea. Bold the new words with `**…**`.
4. `figure` (SVG) wherever a picture explains better than words: every maths and science lesson has at least one. Draw it yourself, simply and correctly.
5. `keyTerms`: every new term on these pages with a plain definition.
6. `rule`: every rule, law or formula, boxed, with `formula` in LaTeX and `units` when there are any.
7. `heading` "أمثلة محلولة" / "Worked examples": the book's own examples first, solved step by step with each step explained, then at least one new example of the same type. At least 2 in total.
8. `commonMistake`: 2–4 mistakes students really make on this idea, each with the correction.
9. `summary`: 3–6 bullets.
10. `heading` "تحقق من فهمك" / "Check your understanding" + 3–5 `question`s (mix `mcq`, `fill`, `short`), each with `answer`, worked `solution` steps and `bookPage`.

## Rules
- Mark exercises and parts the way the book does (G7): write the book's own number as `[[7]]` before the exercise, in `prompt`, `answer` and the first `solution` step of that part, in the book's order. Never invent labels such as (أ) (ب). If the book itself uses letters, write its letter: `[[B]]`. An exercise you add yourself has no number, so make it its own question instead of a part.
- Teach everything on the item's pages, including what the 4-minute video left out. Teach nothing beyond them (C1, C4).
- Use the book's terms, symbols and conventions exactly, even when another convention is common (C2). If the book seems wrong or unclear, follow it and add a note in your reply, not on the page (C3).
- Language: Modern Standard Arabic, short sentences, talk to the student as "you" (D1, D2). English subject: English.
- Maths only in `$…$` or `rule.formula`; never plain-digit exponents.
- `mcq.answer` equals one of `choices` exactly.
- Keep the page between about 600 and 1,500 words of text.

Write the file and stop. Last line of your reply: `blocks: <n>, words: <n>, questions: <n>`.
