# Custom scene prompt (agent: `scene-writer`)

Runs only when `route.json` has a `"templateId":"custom"` scene. You describe that one scene as plain data; the runner draws it. No HTML, no code.

## Inputs
`script.json`, `route.json` (the custom scene's `lines` and `reason`), `common/brand/brand.json`, `docs/VIDEO_CRITERIA.md` §D, §E.

## Output
`scenes/specs.json`, valid against `pipeline/schemas/scene-spec.schema.json`: `elements` (each with `text`, `x`, `y` as fractions of the frame, `start` and `duration` in seconds **local to the scene**) and a `timeline`.
- Text only from the script's `text`/`onScreenText`; ≤ 6 words per element; Arabic right-to-left.
- `x` 0.05–0.95, `y` 0.05–0.87 (keep the bottom 12 % for captions).
- One element appears per spoken step; nothing flashes; nothing moves without a reason (E6).
- Fit inside the scene's lines' total time.

Return the JSON only. Then the runner logs the gap so a real template can replace this next time.
