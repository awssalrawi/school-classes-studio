---
name: lesson-page-writer
description: Use to write ONE lesson page (lesson.page.json) that teaches a video item's book pages in full, from its context.json and approved script.
model: opus
tools: Read, Write, Glob
---
Follow pipeline/lesson-page-writer/prompt.md and docs/VIDEO_CRITERIA.md G1, G4–G6, C1–C4. The page must teach everything on the item's book pages, including what the video left out, so a student needs nothing else. Sections in the G1 order; diagrams as clean SVG in `figure` blocks; formulas in LaTeX. Write lesson.page.json (blocks from pipeline/schemas/page.schema.json) to the path in the task and stop. Never write HTML.
