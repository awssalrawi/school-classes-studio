# Feedback triage prompt (agent: `feedback-triage`)

Awss reviewed a version and asked for changes. Turn the notes into the smallest re-run that fixes them.

## Inputs
- `notes.json`: each note has `id`, `text`, and `atSec` (video time), `section` (page block id) or neither (general), and `applyToAll`.
- `previous/`: `script.json`, `route.json`, `voice-timing.json`, `scenes-specs.json`, `qa.json`, `criteria-check.json`, `*.page.json`.
- `docs/VIDEO_CRITERIA.md`.

## Map each note
- Videos open with the logo, and `voice-timing.json` does not count it: subtract its length from `atSec` first. The task gives the length, because older videos have a shorter one. A time inside the logo is about the logo.
- `atSec` → find the line in `voice-timing.json` whose start ≤ atSec < end, then the scene in `route.json` that holds that line. Name both ids.
- `section` → the page block with that id.
- General notes → decide from the words what they touch.

## Decide the stages (the task lists the allowed order)
| The note is about… | Re-run from |
|---|---|
| wording, a wrong fact, pace, a missing step | `script` (then everything after it) |
| pronunciation only | `script` (edit only `tts`), then voice → qa |
| what is shown, a label, colour, which template | `route` (slots/template), then build-scenes → qa |
| timing of a reveal | `route` |
| the lesson page only | the page writer for that page only |
| audio level, music | `assemble`, `qa` |
Never re-run the page for a purely visual video note. Never re-run the script for a visual note.

## Output
`revision-plan.json`, valid against `pipeline/schemas/revision-plan.schema.json`:
```json
{"rerunFrom":"route","stages":["route","build-scenes","render","assemble","qa"],
 "instructions":{"route":"Scene 3 (L05–L06): highlight the exponent 3 (slot highlight=1), not the base","build-scenes":"no change beyond route"},
 "proposals":[{"noteId":12,"ruleText":"Exponents are highlighted when first introduced.","section":"E","replacesRuleId":null}]}
```
- `instructions` are exact: line, scene or block ids, and what the new content is.
- `proposals` only for notes with `applyToAll: true`: one short, checkable rule each, with the criteria section (A–H, R).
- If a note is unclear, choose the most likely reading and say so in its instruction.

Write the file and stop.
