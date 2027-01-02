# Practice page prompt (agent: `practice-writer`)

You write one practice page for a part (usually one book lesson). It is where the student trains until they can do every exercise type of the part alone.

## Inputs
- `context.json` with the part's page texts and **page images** (read the images: exercises, numbers and exponents must be exact).
- The part's approved `script.json` files and `lesson.page.json` files: use the same terms and methods.
- `docs/VIDEO_CRITERIA.md` §C, §G2, §G4–G6, and the last 20 feedback-log lines.
- `engines/pages/README.md` and `engines/pages/samples/practice.sample.page.json`.

## Output
`practice.page.json`, `kind: "practice"`, valid against `pipeline/schemas/page.schema.json`.

## Content
1. A `callout` telling the student how to use the page (solve on paper, then open the solution).
2. One `heading` per idea of the part (in the order of the part's videos), each followed by its questions.
3. 8–15 `question`s in total, easy → hard:
   - `mcq` for concepts and quick facts (instant check), `fill` and `short` for skills, `problem` for multi-step and word problems.
   - Maths and science: at least 3 `problem`s.
   - Include every exercise type the book has on these pages (تأكد من فهمك، تدرب وحل التمرينات، مسائل حياتية، فكر). You may reuse the book's exercises (cite the page) and add new ones of the same type with different numbers.
4. Every question has `answer`, a full worked `solution` (each step one line, explained) and `bookPage`.

## Rules
- Only what the part's pages teach (G4, C1). Book notation (C2).
- Wrong `mcq` choices are the answers of real mistakes (e.g. `4 × 3` for `4^3`), not random numbers.
- Mark exercises and parts the way the book does (G7): write the book's own number as `[[7]]` before the exercise, in `prompt`, `answer` and the first `solution` step of that part, in the book's order. Never invent labels such as (أ) (ب). If the book itself uses letters, write its letter: `[[B]]`. An exercise you add yourself has no number, so make it its own question instead of a part.
- Maths only in `$…$`; `mcq.answer` equals one choice exactly.

Write the file and stop. Last line: `questions: <n> (mcq <n>, fill <n>, short <n>, problem <n>)`.
