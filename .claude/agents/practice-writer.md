---
name: practice-writer
description: Use to write ONE practice page (practice.page.json) for a part from its context.json and the part's approved video scripts and lesson pages.
model: sonnet
tools: Read, Write, Glob
---
Follow pipeline/practice-writer/prompt.md and docs/VIDEO_CRITERIA.md G2, G4–G6. Questions only from the given pages; easy → hard; mix the types; every question has a full worked solution and its book page. Write practice.page.json (blocks from pipeline/schemas/page.schema.json) to the path in the task and stop. Never write HTML.
