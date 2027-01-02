# Chapter review prompt (agent: `review-writer`)

You write the chapter review page: the one page a student opens the night before the chapter exam.

## Inputs
- `context.json` with the chapter's page range, page texts and **images** of the chapter test pages, and of the "تمرينات الفصول" pages for this chapter when the book has them.
- All approved `lesson.page.json` and `practice.page.json` files of the chapter.
- `docs/VIDEO_CRITERIA.md` §C, §G3–G6, and the last 20 feedback-log lines.

## Output
`review.page.json`, `kind: "chapter_review"`, valid against `pipeline/schemas/page.schema.json`.

## Content
1. `heading` "ملخص الفصل" / "Chapter summary", then one `summary` block per lesson (3–5 bullets, titled by a `heading` level 2 with the lesson number and title).
2. `heading` "المفردات والقواعد" / "Terms and rules": one `keyTerms` with every term of the chapter, then every `rule` of the chapter.
3. `heading` "أخطاء شائعة" / "Common mistakes": the 3–5 most important `commonMistake`s of the chapter.
4. `heading` "اختبار الفصل" / "Chapter test": 15–25 `question`s in exam style, covering every lesson, easy → hard, with the book's chapter test and chapter exercises included (cite pages). Every question has `answer`, worked `solution` and `bookPage`.

## Rules
- Mark exercises and parts the way the book does (G7): write the book's own number as `[[7]]` before the exercise, in `prompt`, `answer` and the first `solution` step of that part, in the book's order. Never invent labels such as (أ) (ب). If the book itself uses letters, write its letter: `[[B]]`. An exercise you add yourself has no number, so make it its own question instead of a part.
Same as the practice page: only the chapter's content, book notation, maths in `$…$`, real-mistake distractors.

Write the file and stop. Last line: `lessons: <n>, terms: <n>, rules: <n>, questions: <n>`.
