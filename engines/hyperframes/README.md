# HyperFrames scene kits

Every 2D scene of a lesson video is a **ready-made template** filled with a few slots. The AI never writes scene code (BUILD_PLAN 6b). Claude owns these files.

```
kits/
├── _base/            base.css + base.js: the shared look and helpers (single source)
├── sync_base.py      copies _base into every scene.html between the BASE markers
├── preview.py        renders a template from its example.json without the pipeline
├── subjects.json     class subject (English name) → kit folder
├── common/           any subject: hook-question, goal, key-term, recap, check-question, end-card
└── math/             story, bar-model, balance-scale, move-term, equation-build, worked-example, number-line, table
```

## A template folder
| File | Purpose |
|---|---|
| `scene.html` | One self-contained HyperFrames composition (MiniJinja + JS). |
| `template.json` | `title`, `use` (when the route should pick it), `engine` (`html`, `blender`, `aivideo`), `minSec`, `maxSec`. |
| `slots.schema.json` | What the route must fill. `additionalProperties: false`; text slots have `maxLength`. |
| `example.json` | `language`, fake `lines` (`id`, `text`, `sec`) and filled `slots`; used by `preview.py` and as the route's example. |

A kit folder can also hold `kit.json`. `{"subtitles": false}` turns subtitles off for that subject (maths, M3). Without the file they are on.

## Data a scene receives
The runner (`media::build`) renders `scene.html` with MiniJinja (HTML autoescape, strict undefined) and puts the same data in `window.SCENE`:
- `slots` (validated), `timing` (this scene's lines: `id`, `text`, `start`, `end`, `words` in absolute seconds), `start`, `duration`, `language`, `brand` (`common/brand/brand.json`).
- `assets.fonts_css`, `assets.katex_css`, `assets.katex_js`, `assets.gsap_js`: offline fonts (IBM Plex Sans Arabic, Inter; Aref Ruqaa and Cabin Sketch for the chalkboard), KaTeX and GSAP, inlined so a render needs no network. Use them with `|safe`; never put slot text through `|safe`.

## Rules for writing a template
- Copy an existing `scene.html` to start. Keep the BASE markers; edit shared look only in `_base/` and run `sync_base.py`.
- Put slot text on the page **only** with the `rich()` helper (text nodes + KaTeX for `$…$`) or `tex()` for LaTeX slots. Never `innerHTML` with slot data.
- Times come from line ids: `at("L05", 0.1)` = local seconds 10 % into line L05. Never hard-code seconds; `nth(i)` is the fallback when a slot has no `at`. `when(items, first)` gives the times for a list; items that share a line appear on their own word (`at` like `L02:الإناث`, or the item's caption found in the line), else spread in order; `first` puts the first one at 0. `cue(id, text)` is the time the voice says the first word of `text`.
- No empty first frame: `enter()` shows anything due in the first 0.4 s from frame 0.
- One root `#root` with `data-composition-id="scene"`, one `#stage.clip` covering `duration`, one paused timeline registered as `window.__timelines["scene"]`. Use `fromTo`, no timers, no randomness, no network.
- Keep content inside the safe box (96 px sides, nothing in the bottom 150 px: captions). Entrances ≤ 0.6 s, no idle motion (E6).
- Arabic: the document is `dir="rtl"`; numbers, number lines and maths stay LTR (`.math`, `direction:ltr` on SVG text).
- After adding or changing a template: run `preview.py`, render, look at the last frame and one frame per line. Add the template to the list above.

## Chalkboard theme (maths text, VIDEO_CRITERIA M9)
Put `class="board"` on `#root` and the shared base does the rest: a green slate with a wooden frame and chalk tray (drawn once on a canvas), chalk colours through the usual CSS variables (`--ink` white, `--accent` yellow, `--warn` pink, `--primary` blue), the `#chalk` SVG filter on `#stage`, Aref Ruqaa for Arabic and Cabin Sketch for numbers and Latin (also inside KaTeX). `enter()` then **writes** the element in its reading direction with a chalk stick at the tip instead of fading it in.
- Use the theme variables, never hard-coded colours: `--surface`, `--on-fill`, `--hi-bg`, `--unk-bg`, `--unk-ink`, `--plate`, `--jump`, `--shadow`, or `colour("name")` in JS. The board sets them all.
- Filled blocks read badly in chalk: give a board template outline styles under `#root.board …` after its own CSS.
- Per-frame work (the stick, the write progress) runs from a function property tweened on the timeline, because a seek with events suppressed skips `onUpdate` callbacks.

## Adding a subject kit
Create `kits/<subject>/`, map the subject in `subjects.json`, and start with 3–5 templates that cover the subject's most common visuals. A 3D template sets `"engine":"blender"` in `template.json` and uses a model from `engines/blender/kit/` (Phase 6c).
