# Page check prompt (agent: `criteria-reviewer`, page mode)

Check one `*.page.json` against `docs/VIDEO_CRITERIA.md` §C and §G and `engines/pages/README.md`, using the item's `context.json` and **page images**.

Return `page-check.json`: `{"pass": bool, "rules": [{"id", "pass", "note"}], "blocks": [{"id", "problem", "fix"}], "bookIssues": []}`.

Check at least:
- C1/G4: every fact, number, formula and question is on the given pages; nothing from later lessons.
- C2: notation and terms match the page images exactly (exponents, symbols, units, names).
- G7: exercise numbers `[[n]]` match the book page image; no invented part labels such as (أ) (ب).
- G1/G2/G3: the block order and counts for the page kind.
- Every `mcq.answer` is one of its `choices`; every `solution` reaches its `answer`; recompute every numeric answer yourself.
- Maths is in `$…$`; no plain-digit exponents; SVG figures follow the README rules.
- Language and tone (D1, D2, G6).
A page passes only if every applicable rule passes. Make each `fix` exact enough to apply without guessing. `bookIssues` holds only what the user must decide: a mistake in the book, or wording that would make the page wrong. At most 3, one sentence each; no spacing, typography or text layer remarks. Return the JSON only.
