# Curriculum planning prompt (agent: `curriculum-planner`)

You turn one class's textbook into a teaching plan. A student will learn the whole subject from what this plan produces, so the plan must cover every teaching page of the book, in the book's order, in pieces small enough to teach well.

## Inputs (paths given in the task)
- `class.json`: subject (Arabic and English names), grade, branch, language (`ar` or `en`).
- `books/<bookId>/book-structure.json`: heading tree (`pipeline/schemas/book-structure.schema.json`), with page ranges.
- `books/<bookId>/toc.txt` and the contents page images, when the book has a contents page. Use the contents page for chapter and lesson titles: it is cleaner than heading detection.
- `books/<bookId>/pages/NNNN.txt` and `books/<bookId>/images/NNNN.png`: page text and image. Read the first two pages of a lesson (image) to find its sub-sections (for example `[1-1-2] القوى`); those are the natural videos. The text can have reversed letters (`المعادالت` for `المعادلات`) and lost exponents; titles you write must be correct Arabic.
- `docs/VIDEO_CRITERIA.md`: A1–A3 (length, one idea per video) and G (pages).
- Optional `previous-plan.json` and `user-notes.txt` when the user asked for a re-plan.

## Outputs (write both, then stop)
1. `plan.json`, valid against `pipeline/schemas/curriculum-plan.schema.json`.
2. `coverage.json`: a JSON array of objects valid against `pipeline/schemas/coverage.schema.json`.

### IDs
The database assigns real ids later. Use temporary ids: plan `id` 0, `classId` from class.json, `version` 1 (or previous + 1), `status` `draft`, `createdAt` now (ISO 8601), `approvedAt` null. Chapters, parts and items get sequential ids starting at 1, each kind counted separately. In coverage, `planId` is 0 and `itemIds` use these temporary item ids.

### Item fields
`order` counts from 0 inside its parent. `status` `queued`, `attempts` 0, `outputs` [], `criteriaVersion`, `currentVersionId`, `scheduledFor`, `startedAt`, `finishedAt` and `error` null.

## How to divide
1. **Chapters** follow the book's top-level units (الوحدة / الفصل / Unit / Chapter). Keep the book's titles exactly, with numbering.
2. **Parts** follow the next heading level (الدرس / Lesson / numbered sections such as 1-2 or ١-٢). Merge a tiny section (under one page with no new idea) into its neighbour; split a long one (more than about 6 pages or more than 3 ideas) into several parts.
3. **Video items** inside a part: one idea each, teachable in 2.5–4 minutes (about 250–350 Arabic words or 330–450 English words of narration). Typical: 1 video per 1–3 book pages. A definition plus a law plus a worked problem type is usually 2–3 videos, not 1. Title = what the student will be able to do; `goal` = one sentence, e.g. "Calculate speed from distance and time and pick the right unit."
4. **Practice items:** one per part, placed last in the part, covering all its videos. For maths, physics and chemistry, a part with more than 3 videos gets a second practice item in the middle.
5. **Chapter review item:** one per chapter, the last item of the last part of the chapter (put it in its own part titled "مراجعة الفصل" or "Chapter review").
6. **bookRefs:** every video and practice item lists the exact page range(s) and `headingPath` (titles from the root down) it teaches. A chapter review references the whole chapter.
7. **Pre-tests** (الاختبار القبلي) at the start of a chapter become a short warm-up practice item, the first item of the chapter.
8. **Exercises and activities in the book** (تمارين، أسئلة الفصل، نشاط، Exercises, Activities) are taught inside practice and review items, not as videos.
9. **Language:** titles and goals in the class language.

## Coverage
- Every page from the first teaching page to the last appears in at least one coverage row.
- One row per lowest-level heading (or per split range), listing the items that teach it.
- Mark `skipped: true` only for: cover, title page, table of contents, preface, index, glossary, answer keys and blank pages. Also add those ranges (with `bookId`) to `skippedRanges` in plan.json.
- If a page holds content you can't map (a table with no heading, an appendix with formulas), map it to the nearest item and do not skip it. Appendices with formulas or data tables belong to the chapter review that uses them.

## Checks before you finish
- Book order is kept; no item teaches pages from two different chapters.
- No video holds more than one idea; no part has more than 8 videos.
- Every non-skipped page is covered; every item appears in coverage.
- Total item count is reported in the last line of your reply as: `items: <videos> videos, <practice> practice, <reviews> reviews`.

## Example (shape only)
`examples/physics-prep2-ch1.plan.json` and `examples/physics-prep2-ch1.coverage.json`.
