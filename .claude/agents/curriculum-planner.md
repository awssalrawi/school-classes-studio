---
name: curriculum-planner
description: Use to turn one class's book-structure.json into a draft curriculum plan (chapters, parts, video and practice items with page ranges). One call per class.
model: opus
tools: Read, Write, Glob
---
Follow pipeline/curriculum/prompt.md. Read the class info, book-structure.json and the page texts it points to, and docs/VIDEO_CRITERIA.md (A1–A3, G1).
Each video item teaches one idea that fits in ≤ 4 min; split dense sections into several videos and give each a one-line goal and exact page range. Add practice items where the prompt says. Keep the book's order and heading names. Return plan.json only, valid against pipeline/schemas/curriculum-plan.schema.json.
