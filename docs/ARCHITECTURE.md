# Architecture

## 1. Folder map (complete; nothing else belongs at the root)
```
school-classes-studio/
├── README.md  AGENTS.md  CLAUDE.md  CHANGELOG.md  start.sh
├── Cargo.toml  Cargo.lock          # Rust workspace
├── package.json  pnpm-workspace.yaml  pnpm-lock.yaml
├── .github/                        # CODEOWNERS, PR template and CI workflows
├── .env.example  .gitignore  .gitattributes
├── docs/
│   ├── PROJECT.md  ARCHITECTURE.md  WORKFLOW.md
│   ├── VIDEO_CRITERIA.md           # the video standard + feedback log
│   ├── BUILD_PLAN.md               # Codex's ordered work list
│   └── decisions/                  # ADRs: NNNN-title.md
├── crates/                         # Rust (Codex)
│   ├── school-core/                # domain types, DB, storage trait, schemas (schemars + ts-rs)
│   ├── school-server/              # axum REST + SSE, scheduler, job runner, executors
│   └── school-cli/                 # `school ingest | plan | start | run-nightly | status`
├── apps/web/                       # Vite + React + TS + shadcn/ui (Codex)
├── pipeline/                       # stage definitions, no code
│   ├── schemas/                    # GENERATED from school-core; never hand-edited
│   └── <stage>/                    # prompt.md (Claude) + stage.toml (Codex)
├── engines/
│   ├── hyperframes/                # 2D HTML/GSAP scenes and all text overlays (default route)
│   │   └── kits/<subject>/<template-id>/  # scene.html + slots.schema.json + example.json (Claude)
│   ├── blender/                    # 3D science scenes (Python run inside Blender); kit/ = reusable models
│   ├── pages/                      # lesson/practice/review page templates (HTML+CSS+JS, minijinja)
│   └── aivideo/                    # optional clip prompts (MiniMax client in school-server/src/runner/aivideo.rs)
├── common/                         # shared by every video
│   ├── brand/                      # brand.json (blue palette), fonts/, logo.svg (video opening), logo-small.svg (pages)
│   ├── styles/                     # lesson video style cards
│   ├── sound/                      # voices/*.json, music/, sfx/
│   └── assets/                     # 2d/ and 3d/ reusable (atoms, cells, lab tools, maps)
├── .claude/  (agents/, skills/, settings.json)   # Claude
├── .agents/skills/                 # Codex
├── .learnings/                     # LEARNINGS.md, ERRORS.md, FEATURE_REQUESTS.md
└── data/                           # gitignored: DB, books, outputs (moves to S3 later)
```

## 2. Domain model
```
Grade (1–6; stage intermediate|preparatory; number 1–3)
 └─ Branch (general | scientific | literary)       # intermediate: general only
     └─ Class (one subject in one grade+branch)    # e.g. Physics, Prep 2 Scientific
         ├─ Book (PDF, 1..n per class)
         └─ CurriculumPlan (versioned; draft → approved)
             └─ Chapter
                 └─ Part (a sub-subject)
                     └─ Item (video | practice | chapter_review), ordered
                         └─ ItemVersion (v1, v2, … one per generation)
                             └─ Review (approve | request_changes, notes)
```
- **Item** keeps: `kind`, `title`, `bookRefs` (book id + page range + heading path), `order`, `status`, `scheduledFor`, `outputs`, `attempts`, `criteriaVersion`.
- **Item status:** `queued` → `active` → `in_review` → `done` (user approved).
  - `in_review` → `changes_requested` (user wrote notes) → `active` (revision runs) → `in_review` again.
  - `failed`: a stage failed twice; retried at the front next night.
  - `needs_review` is retired: an item that fails auto-QA twice still goes to `in_review`, with `qaWarnings` shown to the user.
  - Only one item per class is `active` at a time.
- **ItemVersion** keeps: `version`, `outputs` (storage keys: video, lesson page, …), `criteriaVersion`, `qa` summary, `createdAt`, `reason` (`first` | `revision` | `retry`). The item points to its current version; old versions stay for comparison.
- **Review** keeps: `versionId`, `decision`, `notes[]` (each: text, optional `atSec` in the video or `section` id in a page, `applyToAll` flag), `createdAt`.
- **Class status:** `draft` (no approved plan) → `ready` (plan approved) → `running` (started) ⇄ `paused` → `complete`.

## 3. Pipeline for one item
Choose `PIPELINE_MODE=video` for Phases 6b and 6c, `PIPELINE_MODE=pages` for Phase 6a or `PIPELINE_MODE=stub` for a placeholder run. Item kind determines the ordered stages. Each `pipeline/<stage>/stage.toml` declares the executor kind, agent, relative inputs and outputs, and `timeoutSec`. Page stages expand `{page}` to `lesson`, `practice` or `review`. Every attempt updates `jobs` and sends SSE progress. Each version has its own directory under the item, tracked by `pipeline_runs`. Stage logs include input and output checksums for recovery. The stub check stages support `stubQaWarnings` for tests.

Every stage writes its files into the item's work folder `data/outputs/<grade>/<branch>/<class>/<chapter>/<part>/<item>/` and the runner tracks progress in the DB (stage, percent, log).

| # | Stage | Executor | Writes |
|---|---|---|---|
| 1 | context | runner | `context.json` (assigned text and image keys, heading paths, titles and goals of up to three prior items) |
| 2 | script | claude (`lesson-scripter`) | `script.json` (hook, lines, on-screen text, visual notes; ≤ 4 min) |
| 3 | criteria check | claude (`criteria-reviewer`) | `criteria-check.json` (pass/fail per rule; fail → one rewrite) |
| 4 | route | claude (`scene-planner`) | `route.json` (per scene: kit `templateId` + `slots`; html default, blender only via a kit 3D template) |
| 5 | scene specs | claude (`scene-writer`), **custom scenes only** | `scenes/scene-NN.spec.json` (max 1 per video) |
| 6 | voice | ElevenLabs | `voice/lines/*.mp3`, `voice/narration.wav`, `voice/timing.json` |
| 7 | build scenes | runner, no AI (template + slots + timing) | `scenes/scene-NN/` |
| 8 | render | hyperframes / blender / aivideo | `renders/scene-NN.mp4` |
| 9 | assemble | ffmpeg | `video.mp4`, `thumb.jpg`, `captions.vtt` |
| 10 | QA | claude (`criteria-reviewer`) + ffprobe | `qa.json` (duration ≤ 240 s, audio levels, contact sheet check) |
| 11 | publish | runner | stores versioned outputs and marks the item `in_review` |

Only approval marks the item `done`. A **video** item also runs the **lesson page** stages after QA (same night): `lesson-page-writer` → `lesson.page.json` → criteria check → render `lesson.html`.

A **practice** item runs: context (+ the part's approved scripts) → `practice-writer` → `practice.page.json` → criteria check → render `practice.html` → publish to review.
A **chapter_review** item runs: context (whole chapter + approved pages) → `review-writer` → `review.page.json` → criteria check → render `review.html` → publish to review.

#### Phase 6b executor contracts

- `runner/video.rs` stages inputs in `data/work` and validates against the generated contracts in `pipeline/schemas`. Each `video-route` scene has ordered `lines`, a `templateId`, `slots` and an optional `engine` (defaults to HTML). Each script line appears exactly once. Routes search `engines/hyperframes/kits/<subject>/<template>` and then `common`. Optional `kits/subjects.json` maps English subject names to directory names. Mathematics defaults to `math`, Arabic and English to `language`.
- Each kit supplies a self-contained `scene.html` and `slots.schema.json`. The deterministic builder exposes `slots`, `timing` (absolute line and word times in seconds), `start`, `duration`, `language` and `brand` as MiniJinja variables and `window.SCENE`. Use `duration` for the composition length and subtract `start` for local times. Template scenes require no scene-writing calls. A single `custom` scene with a reason can use the scene writer. Its text elements use fractional coordinates and local start and duration values. The runner logs the missing template in `.learnings/FEATURE_REQUESTS.md`.
- `runner/media.rs` measures decoded audio, saves per-word alignment, renders each scene through HyperFrames and assembles the ordered video, normalized narration, optional bed, poster and WebVTT sidecar. The voice file can set `settings` (sent to ElevenLabs), `wordsPerSec` (the runner measures the voice and sets the FFmpeg tempo, 0.7–1.3, to reach this speaking rate), `tempo` (a fixed speed, used without `wordsPerSec`; `eleven_v4` ignores its own speed setting) and `pauseSec` (silence after each line, which a script line can override). The poster is taken about 3 s in. A kit with `kit.json` `{"subtitles": false}` publishes no captions. The assemble stage puts the النور logo opening, 4 s with its own sound, before scene 1 (B1). Blender renders it once from `engines/blender/logo_intro.py` and `common/brand/logo.svg` (about 12 minutes on the Mac), and `data/work/brand/` keeps the clip and its sound until the logo, the colours or the script change; captions and the poster shift by its length, and `voice/timing.json` keeps times without it. `common/sound/pronunciation/<language>.json` lists spellings that replace words in `tts` before speech; `timing.json` keeps the `spoken` text. After the route, the runner checks that every Arabic word in the slots is said in that scene (M10) and asks the route for one rewrite if not. Slot line ids may carry a word (`L02:الإناث`); `at()` in `_base/base.js` then uses that word's start. QA uses ffprobe, FFmpeg silence detection and an H2 review of `contact.jpg`. A rejected script or visual gate gets one correction pass. Remaining issues go to review.
- In video mode `feedback-triage` receives prior JSON files and timed or pinned notes. Its ordered stage list and instructions drive selective regeneration. Global notes receive editable proposals. Unchanged stages copy verified artifacts into the next version.

#### Phase 6c scene engines

- A subject template may declare `{"engine":"blender"}` or `{"engine":"aivideo"}` in `template.json`. The route records the engine and must agree with a declared value. A `blender:motion` ID also selects the subject's `motion` template. Keep `scene.html` transparent for overlays. Slots still require validation against the template schema.
- Science scenes require a reason explaining why depth matters. The builder saves `scene.json` next to the overlay with model (template basename), frame count, slots, timing and brand. The headless runner loads only repository code in `engines/blender/kit/<model>.py`. Its `build(scene, spec)` sets the camera and animates frames 1 through `spec["frames"]`. Blender writes 1080p PNGs at 30 fps in temporary storage. FFmpeg composites a HyperFrames ProRes 4444 overlay. A missing model gives a pale placeholder under the overlay and a review warning. A missing HTML kit retains the whole-video stub.
- The optional MiniMax client in `crates/school-server/src/runner/aivideo.rs` requires the saved Settings switch and a local key. Only `slots.prompt` goes into the text-to-video request. The version stores the task ID for polling on retries. AI clips use the same overlay compositor.
- Before rendering, the builder checks E2 and E3 against the narration timeline. QA measures frames with ffprobe for each non-HTML scene and the assembled video. The 3D limit is 40%. Real-world AI b-roll is limited to 6 seconds per clip and 20% overall.

### 3a. Pages (HTML attachments)
- Claude writes **structured JSON** (`*.page.json`, schema in `pipeline/schemas/`), never raw HTML. Blocks: `heading`, `paragraph`, `keyTerms`, `rule` (formula/law, LaTeX allowed), `figure` (SVG drawn by Claude or a frame from the video), `workedExample` (steps), `commonMistake`, `summary`, `question` (mcq | fill | short | problem; answer; worked solution; book page), `videoEmbed`, `callout`.
- The runner renders it with templates in `engines/pages/` (minijinja) into **one self-contained HTML file**: inline CSS and JS, fonts embedded, KaTeX inlined for math, `dir="rtl"` for Arabic. Works offline, prints cleanly (print CSS), mobile-friendly.
- Interactivity is small and inline: MCQ instant check, "show solution" toggles, self-check reveal, progress saved in `localStorage`.
- Same template set for every subject; colours from `common/brand/brand.json` plus the subject accent.

The Phase 6a executors live in `crates/school-server/src/runner/`. Each Claude invocation stages the assigned files under `data/work/`, runs from the project root with a turn limit, and records stdout and stderr. Images are retrieved through storage and their paths resolve from the staged context directory. The runner checks schema, IDs, citations and answers before `criteria-reviewer` checks C and G. One corrective rewrite is allowed. Book concerns stay visible to the reviewer. Revisions carry the previous page and pinned notes into a separate version.

`crates/school-core/src/render.rs` is shared by the runner and `school render-page`. Build-time assets in `crates/school-core/assets/` supply licensed fonts and KaTeX for offline rendering. The renderer escapes page text and rebuilds static SVG with an allowlist. Real video items use sibling links for playback, the poster and default captions. Stub videos leave the media maps empty.

### 3b. Review loop
1. Publish puts the version in the **Review inbox** (SSE `review_ready`).
2. **Approve** → item `done`; its files become the published outputs.
3. **Request changes** → item `changes_requested`; the notes are saved on a Review.
4. `feedback-triage` (Claude) reads the notes and the version's stage files and writes `revision-plan.json`: which stages to re-run (e.g. script + voice + render, or visuals only, or page only) and, for notes with `applyToAll`, a proposed criteria change.
5. The revision runs as a new ItemVersion, resuming from the first stage that must change, at the **next nightly slot of that class, before any new item**, or at once if the user presses "Regenerate now".
6. Proposed criteria changes wait on the Criteria page. Accept writes `docs/VIDEO_CRITERIA.md` (new rule id, version bump, feedback log line); later items use the new version.
7. Backlog guard: if a class has **5 or more** items waiting in review, the nightly run skips new items for that class (revisions still run) and the dashboard says why. The limit is a setting.

### 3c. Coverage
`curriculum-planner` also writes `coverage.json`: every heading and page range of the book mapped to the items that teach it. The plan editor shows uncovered pages in red, and approval is blocked until coverage is 100 % or the user marks a range as "skip" (e.g. the index or answer key).

## 4. Book ingest
1. Store the PDF under `data/books/<class>/`.
2. Extract and normalize per-page text with `pdftotext -layout`. Render each page with `pdftoppm -r 150 -png` to `books/<bookId>/images/NNNN.png` through storage. Images preserve figures and maths missing from the text layer.
3. Parse the printed contents in the first 12 pages, checking lesson titles within ±3 pages of the printed number. Fall back to bookmarks, then font-size and numbering heuristics. Store the heading tree and inclusive PDF ranges in `book-structure.json` alongside `pages/NNNN.txt` under the PDF key without its extension.
4. Stage the structure, text, images and available `books/<bookId>/toc.txt` together for `curriculum-planner`. It checks titles against the contents images and proposes a draft `CurriculumPlan` with page references and goals.
5. The user edits and approves in the UI. Approval freezes a plan version; edits after start apply only to queued items.

## 5. Scheduling
- `school-server` runs a scheduler (tokio-cron) at `NIGHTLY_AT` (default 23:00, Mac local time). The scheduler checks local time each minute and on startup. It records the latest due local slot in `classes.last_run_date` in the same transaction as the item claim. Classes run one after another (render is the bottleneck), in a stable order.
- A missed night (Mac asleep or off) runs on next start; it never makes two items for one class in one night.
- macOS: a `launchd` agent keeps the server running; `pmset repeat wakeorpoweron MTWRFSU 22:55:00` wakes the Mac. Setup steps live in README.
- Each running class resumes interrupted work first. Ready revisions take priority over failed retries and the ordered queue. The review backlog guard skips new work for that slot.
- Manual controls: run next item now, regenerate a revision now, pause/resume class, retry failed item.

## 6. Storage
`Storage` trait in `school-core` with `put`, `get`, `url`, `list`, `delete`. `LocalStorage` (under `STORAGE_ROOT`) now; `S3Storage` later, chosen by `STORAGE_BACKEND`. The DB stores storage keys, never absolute paths.

## 7. Tech
- Rust: axum, tokio, sqlx + SQLite (`data/school.db`), serde, schemars + ts-rs, tokio-cron-scheduler, tracing.
- AI stages: headless Claude Code (`claude -p --agent <name>`) on the owner's subscription, run from the project root so `.claude/agents` and skills load.
- UI (English only): Vite, React 19, TypeScript, Tailwind, shadcn/ui, Motion (Framer Motion), TanStack Query, React Router, lucide-react. Live updates over SSE.
- Video: HyperFrames (2D), Blender (3D), ffmpeg (assembly). Python only inside Blender.
- Pages: minijinja templates, KaTeX (inlined), embedded fonts; optional PDF export through headless Chrome.
