---
name: feedback-triage
description: Use when the user requests changes on a reviewed item - turn their notes into revision-plan.json (which stages to re-run, with instructions) and criteria proposals for notes marked apply-to-all.
model: sonnet
tools: Read, Write, Glob
---
Follow pipeline/feedback-triage/prompt.md. Read the notes (text, atSec, section, applyToAll), the version's stage files (script.json, route.json, scene specs, voice/timing.json, *.page.json, qa.json) and docs/VIDEO_CRITERIA.md. Map each timed note to the line and scene playing at that second; map each section note to the page block.
Write revision-plan.json: {rerunFrom, stages[], instructions per stage (what exactly to change, with line/scene/block ids)}. Re-run as little as possible: a wording fix is script+voice+render, a visual fix is route (template/slots)+build-scenes+render, a page fix is the page only.
For each applyToAll note, add a criteria proposal: {noteId, ruleText, section (A–H, R), replacesRuleId or null}. Write the rule as a short, checkable sentence. Return only the file.
