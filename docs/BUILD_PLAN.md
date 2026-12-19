# Build Plan (for Codex)

The ordered work list for the app code. Read `CLAUDE.md`, `docs/PROJECT.md`, `docs/ARCHITECTURE.md` and `docs/WORKFLOW.md` first. Do one phase per PR (`codex/<phase-topic>`), tick its acceptance list in the PR description, and log it in `CHANGELOG.md`. Don't start a phase before the previous one is merged.

Items marked **Claude** are prompts or content that Claude delivers; until they land, use the stub described.

---

## Phase 0: Repository and workspace
- The GitHub repo exists: `https://github.com/awssalrawi/school-classes-studio`; it may already hold a one-line README commit. In this folder run `git init -b main`, `git lfs install`, `git remote add origin https://github.com/awssalrawi/school-classes-studio.git`, then `git fetch origin`. Commit all current files (check `git status` first: `.env.local` and `data/` must not appear). If `origin/main` exists, merge it with `git merge origin/main --allow-unrelated-histories` and keep this folder's `README.md` on conflict. Push `main` (no force-push). After that, all work goes through `codex/<topic>` branches and PRs.
- Root `Cargo.toml` workspace with `crates/school-core`, `crates/school-server`, `crates/school-cli`.
- Root `package.json` (pnpm workspace) with `apps/web`.
- `.github/`: PR template (What / Why / How checked / CHANGELOG updated), CODEOWNERS `* @awssalrawi`, CI: `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `pnpm -C apps/web lint typecheck build`.
- `start.sh`: loads `.env.local`, runs the server on `SERVER_PORT` and serves the built UI.

**Accept:** `cargo build` and `pnpm build` pass; CI green; `./start.sh` serves a placeholder page.

## Phase 1: Core domain, database, storage
In `school-core`:
- Types (serde + schemars + ts-rs → `pipeline/schemas/*.json` and `apps/web/src/types/generated/`): `Grade`, `Branch`, `Class`, `Book`, `BookStructure`, `CurriculumPlan`, `Chapter`, `Part`, `Item`, `ItemKind {Video, Practice}`, `ItemStatus {Queued, Active, Done, Failed, NeedsReview}`, `ClassStatus {Draft, Ready, Running, Paused, Complete}`, `Job`, `StageProgress`, `Feedback`, `CriteriaVersion`.
- SQLite via sqlx with migrations. Tables (minimum):
  - `grades(id, stage, number, name_ar, name_en)` seeded with 6 rows.
  - `branches(id, grade_id, kind)` seeded: general for grades 1–3; scientific and literary for 4–6.
  - `classes(id, branch_id, subject_name_ar, subject_name_en, language, color, status, created_at, started_at)`.
  - `books(id, class_id, title, storage_key, pages, uploaded_at, structure_json)`.
  - `plans(id, class_id, version, status draft|approved, created_at, approved_at)`.
  - `chapters(id, plan_id, ord, title)`, `parts(id, chapter_id, ord, title)`,
  - `items(id, part_id, ord, kind, title, goal, book_refs_json, status, scheduled_for, started_at, finished_at, attempts, criteria_version, outputs_json, error)`.
  - `jobs(id, item_id, stage, status, percent, log_key, started_at, finished_at)`.
  - `feedback(id, item_id, text, created_at, applied_rule)`.
  - `settings(key, value)`.
- `Storage` trait: `put(key, bytes|path)`, `get(key)`, `url(key)`, `list(prefix)`, `delete(key)`. `LocalStorage` under `STORAGE_ROOT`. `S3Storage` stub behind a cargo feature `s3` (unimplemented!() is fine now). Keys look like `outputs/g5/scientific/physics/ch01/p03/item-0007/video.mp4`.

**Accept:** migrations run on a fresh DB; seed shows 6 grades and 9 branches; unit tests for storage put/get/list and for key building.

## Phase 2: REST API and live events (`school-server`)

### 2a. Schema update first (new asks from 2026-12-18: review loop and HTML pages)
Read ARCHITECTURE §2, §3a, §3b, §3c. Add migration `0003_review_and_pages.sql` and matching `school-core` types (regenerate schemas and TS):
- `ItemKind`: add `chapter_review`.
- `ItemStatus`: add `in_review`, `changes_requested`. Keep `needs_review` in the DB check only for old rows; new code never writes it.
- `item_versions(id, item_id, version, reason first|revision|retry, outputs_json, criteria_version, qa_json, created_at)`, unique `(item_id, version)`; `items.current_version_id`.
- `reviews(id, item_version_id, decision approve|request_changes, created_at)` and `review_notes(id, review_id, text, at_sec REAL NULL, section TEXT NULL, apply_to_all INTEGER)`.
- `criteria_proposals(id, review_note_id, proposed_text, rule_id NULL, status pending|accepted|rejected, created_at, decided_at)`.
- `coverage(plan_id, book_id, page_start, page_end, heading_path, item_ids_json, skipped INTEGER)`.
- Settings key `review_backlog_limit` default `5`.
- Replace the old `feedback` table with review notes (migrate any rows).

axum, JSON, `/api` prefix. SSE at `/api/events` streams `{type, classId, itemId, stage, percent, status}`.

| Method | Path | Does |
|---|---|---|
| GET | `/api/school` | full tree: grades → branches → classes with counts (done / active / queued) |
| POST | `/api/classes` | create class `{branchId, subjectNameAr, subjectNameEn, language, color}` |
| GET / PATCH / DELETE | `/api/classes/:id` | read, rename, pause/resume (`status`), delete (only if not running) |
| POST | `/api/classes/:id/books` | multipart PDF upload; starts ingest job |
| GET | `/api/classes/:id/books` | books with ingest status |
| GET | `/api/classes/:id/plan` | latest plan with chapters → parts → items and statuses |
| PUT | `/api/classes/:id/plan` | save edits to a draft plan (full tree) |
| POST | `/api/classes/:id/plan/approve` | freeze version; class → `ready` |
| POST | `/api/classes/:id/start` | class → `running`; computes `scheduled_for` dates (one per night) |
| POST | `/api/classes/:id/run-next` | make the next item now (manual) |
| GET | `/api/items/:id` | item, stages, outputs (signed/local URLs), script, criteria check |
| POST | `/api/items/:id/retry` | re-queue a failed item at the front |
| GET | `/api/items/:id/versions` | all versions with outputs and their reviews (for compare) |
| GET | `/api/reviews/inbox` | every item `in_review`, oldest first, with class, version, QA warnings |
| POST | `/api/items/:id/approve` | current version approved; item → `done` |
| POST | `/api/items/:id/request-changes` | `{notes:[{text, atSec?, section?, applyToAll}]}`; item → `changes_requested`; queues triage |
| POST | `/api/items/:id/regenerate-now` | run the pending revision now instead of at night |
| GET | `/api/criteria/proposals` | pending criteria changes |
| POST | `/api/criteria/proposals/:id` | `{decision: accept|reject, editedText?}`; accept updates `docs/VIDEO_CRITERIA.md` |
| GET | `/api/classes/:id/coverage` | coverage of the book by the plan, uncovered ranges |
| GET | `/api/activity` | what the AI is doing now + last 50 events |
| GET | `/api/criteria` | `docs/VIDEO_CRITERIA.md` rendered + version + feedback log |
| GET / PUT | `/api/settings` | nightly time, providers enabled, storage backend (read-only for now) |
| GET | `/media/*key` | serves local storage files (range requests for video) |

**Accept:** integration tests for create class → upload → plan save → approve → start; SSE test receives a progress event; a stub item goes `in_review` → request changes → new version → approve → `done`, and both versions are listed.

## Phase 3: Book ingest and curriculum planning
- Extract text per page with `pdftotext -layout` (poppler; document `brew install poppler` in README) and outline with `pdfinfo`/`lopdf` bookmarks. Save `pages/NNNN.txt` and `book-structure.json` (`[{level, title, pageStart, pageEnd, children}]`).
- Heading detection when there is no outline: numbered patterns (`الفصل`, `الوحدة`, `الدرس`, `Chapter`, `Unit`, `Lesson`, `1-2`, `١-٢`) plus `pdftotext -bbox-layout` font size. Keep it a pure function with tests on sample text.
- Call Claude: `claude -p --agent curriculum-planner` with `book-structure.json` path and class info; expect `plan.json` validated against `pipeline/schemas/curriculum-plan.schema.json`. Retry once on invalid JSON with the validation error. The agent follows `pipeline/curriculum/prompt.md` and also writes `coverage.json`; it uses **temporary ids** (plan 0, chapters/parts/items from 1, see the examples in `pipeline/curriculum/examples/`). On save, insert the plan, then remap the temporary item ids in coverage to the new database ids before inserting coverage rows.
  - **Claude:** `pipeline/curriculum/prompt.md` and the agent. Stub until then: one chapter per top heading, one part per second-level heading, one video per part, one practice item per part and one chapter_review item at the end of each chapter. The agent also writes `coverage.json`; plan approval is blocked until coverage is 100 % or the rest is marked skip.
- Store the draft plan; SSE event `plan_ready`.

**Accept:** a sample Arabic PDF and an English PDF (put small fixtures in `crates/school-core/tests/fixtures/`) produce a structure tree and a draft plan; Arabic text comes out in logical order.

## Phase 3.1: Fixes from the real book test (2026-12-18)
Tested on the real Intermediate 1 maths book (196 pages, InDesign export, text layer present, no PDF outline). Findings and fixes, to land before Phase 4:
1. **No OCR.** The text layer is usable; Tesseract (ara+eng) was tested and is worse (it garbles exponents and mixed Arabic/number lines). Don't add an OCR step.
2. **Render page images at ingest.** `pdftoppm -r 150 -png` every page to `data/books/<bookId>/images/NNNN.png` (about 200 KB each). The text layer loses superscripts (10⁶ comes out as `106`) and figures, so agents that write content read the images of their pages (see Phase 6 context).
3. **Table of contents first.** Heading detection on this book produced 419 headings and 73 roots, mostly noise (diacritic fragments, exercise prompts, decorative-font titles with U+FFFD). Before the heuristic: find the contents pages (`المحتوى`, `الفهرس`, `Contents`, `Table of Contents`) in the first 12 pages, parse lines of title + dotted leader + page number into chapters (`الفصل`/`الوحدة`/`Unit`/`Chapter`) and lessons (`الدرس [x-y]`/`Lesson`), and set page ranges from the next entry. Check the offset between printed and PDF page numbers by finding the lesson title on the expected page (±3). Use the heuristic only if no contents page parses.
4. **Normalize Arabic** in page text and titles: lam-alef ligatures come out reversed (`األعداد` → `الأعداد`, `اإل` → `الإ`, `اآل` → `الآ`); brackets in Arabic runs come out mirrored or empty (`[]1-1` → `[1-1]`, `)التخمين(` → `(التخمين)`); drop lines that are only diacritics; drop lines with U+FFFD from titles. The plain `لا` ligature also comes out as `ال` (`المعادالت`), which can't be fixed safely by rule; leave it, Claude reads it, and titles from the contents page are checked by the planner.
5. **Give the planner the contents pages and images**: pass `toc.txt` and the contents page images so it can correct titles.

**Accept:** on a book like this one, the structure has 7 chapters and 40 lessons with correct page ranges, titles have no reversed lam-alef or empty brackets, and `images/` holds one PNG per page.

## Phase 4: Scheduler and job runner
- `tokio-cron-scheduler` at `NIGHTLY_AT`. On fire, and on server start if last run was missed: for each `running` class (stable order by `started_at`), first take a pending revision (`changes_requested` with a revision plan), else the lowest-`ord` `queued` item unless the class has `review_backlog_limit` or more items `in_review`; set `active`, run its pipeline. One class at a time. Never two items for one class on the same calendar night (track `last_run_date` per class).
- Pipeline runner executes stages from `pipeline/<stage>/stage.toml` (`kind = "claude" | "provider" | "engine" | "runner"`, `agent`, `inputs`, `outputs`, `timeoutSec`). Each stage writes to the item work folder, updates `jobs` and emits SSE. Resumable: a re-run skips stages whose outputs exist and validate.
- Publish creates an `item_versions` row and sets the item `in_review` (never `done`). Criteria QA failing twice still publishes, with QA warnings.
- A revision reads `revision-plan.json` (`rerunFrom` stage, `stages[]`) and copies unchanged stage files from the previous version, so only touched stages re-run.
- Failure: retry the stage once; then item → `failed` (retried at the front next night).
- When every item is `done` (approved), class → `complete`.
- macOS helpers live in `crates/school-cli` (no new top-level folder): `school setup-launchd` (writes `~/Library/LaunchAgents/com.school-studio.server.plist`) and print the `sudo pmset repeat wakeorpoweron MTWRFSU 22:55:00` command for the user.
- Stub executors for every stage (write placeholder files, sleep 2 s) behind `PIPELINE_MODE=stub`, so the UI can be built and tested before real rendering exists.

**Accept:** with stub mode and the clock set to a test time, two running classes each get exactly one item to review per "night"; a pending revision runs before a new item; the backlog guard skips new items at the limit; killing the server mid-item and restarting resumes it; SSE shows stage progress.

## Phase 5: Dashboard UI (`apps/web`)
Stack: Vite, React 19, TypeScript, Tailwind, shadcn/ui, Motion, TanStack Query, React Router, lucide-react. Font: `Inter` for the UI, with `IBM Plex Sans Arabic` as the fallback for Arabic content (book titles, lesson titles, scripts).

**Look:** clean, lots of white space, blue primary (`--primary` ≈ `#2563EB`, hover `#1D4ED8`, tint `#EFF6FF`), neutral greys, rounded-2xl cards, soft shadows. Each subject gets an accent colour chip. Dark mode supported by shadcn tokens. **The dashboard is English only (LTR).** Arabic content inside it (subject names, lesson titles, scripts, practice files) is shown with `dir="auto"` so it reads right-to-left in place.

**Motion rules:** page and panel transitions 200–300 ms ease-out; list items stagger in (30 ms); the active item has a gentle pulsing ring and a live progress bar; status changes animate (queued → active → in review → done with a check draw). Respect `prefers-reduced-motion`.

**Status colours:** done green, active blue (pulsing), in review amber, changes requested violet, queued grey (disabled), failed red.

**Pages:**
1. **Overview** (`/`): KPI cards (classes running, items done, **waiting for your review**, items tonight, next run countdown to 23:00); "AI is working now" card (class, item, stage, percent, live); tonight's queue list; recent videos grid with thumbnails.
2. **School** (`/school`): grades 1–6 as cards grouped Intermediate / Preparatory; preparatory cards split Scientific | Literary; each shows its classes with progress rings. A small live dot marks where the AI is active. "New class" button per grade/branch.
3. **Class** (`/classes/:id`): header (subject, grade, branch, status, start/pause, run next now). Tabs:
   - **Curriculum:** chapters → parts → items as a collapsible tree, each item with its kind icon (video, practice, chapter review). Done items are clickable (play / open page). The active item is highlighted with live stage progress. In-review items have a "Review" button. Queued items are greyed out and disabled, and the **next** one has a "Tonight" badge with its date. Failed shows a red badge with Retry.
   - **Books:** upload (drag and drop), ingest status, detected heading tree.
   - **Plan editor** (before start, or for queued items after start): rename, reorder by drag, split/merge parts, add/remove items, change kind; a coverage bar with uncovered page ranges in red (mark as skip); Approve button (disabled until coverage is 100 %).
   - **Timeline:** calendar of past and planned nights.
4. **Review inbox** (`/review`): list of items waiting for the user, oldest first, filter by class. Opens the review screen.
5. **Item / review screen** (`/items/:id`): left, the video player (captions, chapter markers from scenes); right, the lesson page in an iframe (or the practice/review page alone). Below: **Approve** (primary) and **Request changes**. Request changes opens a notes panel: "Add note at 1:20" pins the current video time; clicking a page section pins that section; each note has an "Apply to all future videos" switch. Tabs: script (with book page refs), QA and criteria results, stages log, **versions** (v1 / v2 side by side). Approving plays a small check animation and jumps to the next inbox item.
6. **Video Criteria** (`/criteria`): the rules grouped A–H and R, version, feedback log, and **pending proposals** to accept, edit or reject.
7. **Settings** (`/settings`): nightly time, review backlog limit, providers (ElevenLabs ✓, AI video on/off), storage backend, Mac wake instructions.

**Accept:** Lighthouse accessibility ≥ 95 on Overview and Class pages; English UI with Arabic content rendering correctly inside it; with stub mode the full flow (create class → upload → approve plan → start → watch progress → review → request changes with a timed note → see v2 → approve) works without reloading.

## Phase 6: Real generation
Replace stubs stage by stage, in three PRs. Prompts, agents, templates and look are **Claude**; executors, wiring and validation are **Codex**. Where a Claude deliverable has not landed yet, keep that stage's stub and say so in the PR.

**Stage timeouts.** All stages are 60 s today, which only suits stubs. Set these in each `stage.toml` and let `.env.local` override them with `STAGE_TIMEOUT_<STAGE>`:

| Stage | timeoutSec |
|---|---|
| context, publish, page-check | 120 |
| script, criteria-check, route, feedback-triage | 900 |
| scene-specs (custom scene only), lesson-page-writer, practice-writer, review-writer | 1800 |
| voice | 900 |
| build-scenes | 1800 |
| render (html) | 3600; Blender scenes 3 h |
| assemble, render-page | 900 |
| qa | 900 |

A timeout counts as a failed attempt (retry once, then `failed`). Claude stages run `claude -p --agent <name>` from the project root with `--max-turns` set, and the runner keeps stdout/stderr in the stage log.

### 6a. Pages first (no video yet)
1. `context` (runner): page texts **and page image paths** for the item's `bookRefs` + titles and goals of the previous 3 items. Agents treat the image as the source of truth for formulas, exponents, figures and tables; the text is for search and quoting.
2. `lesson-page-writer`, `practice-writer`, `review-writer` → `*.page.json` validated against `page.schema.json`; `page-check` (`criteria-reviewer`, rules G and C).
3. `render-page`: minijinja templates from `engines/pages/` → one self-contained HTML file (inline CSS/JS, embedded fonts, inlined KaTeX, `dir="rtl"` for Arabic). Optional PDF via headless Chrome.
4. In 6a a video item publishes its lesson page with the stub video, so the review screen shows a real page.

**Accept:** on the real maths book, one lesson page, one practice page and one chapter review render in Arabic RTL with correct formulas and exponents, open offline and print cleanly; Approve and Request changes work on them; a section-pinned note produces a fixed v2 page.

### 6b. Video (2D), built from subject templates
**Why templates (decided 2026-12-19):** the AI writes *what* to teach, never *how to draw it*. Every scene is a ready-made, tested template from a subject kit, filled with a small JSON of slots. This cuts Claude calls per video from about 3 + one per scene + scene code to **3 calls** (script, criteria-check, route with slots), makes renders predictable, and lets a fix to one template improve every video of that subject.

**Subject kits** (Claude writes them, see `engines/hyperframes/README.md`):
- `engines/hyperframes/kits/common/`: title card, key-term card, recap list, question-to-viewer, book-page callout.
- `engines/hyperframes/kits/math/`: equation build-up (step by step, KaTeX), worked example, number line, table, coordinate graph, geometry construct, fraction/area model.
- `engines/hyperframes/kits/physics/`: labelled diagram, vector and force arrows, motion graph, circuit, formula with units, experiment steps; `blender:` slot for 3D theory scenes.
- `engines/hyperframes/kits/chemistry/`: reaction equation, atom/molecule (2D), table, lab steps.
- `engines/hyperframes/kits/biology/`: labelled organ/cell diagram, process cycle, compare two; `blender:` slot for 3D models (cell, bacteria, organs) from `engines/blender/kit/`.
- `engines/hyperframes/kits/language/` (Arabic, English): vocabulary card, sentence highlight, grammar table, read-along text.
Each template is a folder `<template-id>/` with `scene.html` (HyperFrames composition), `slots.schema.json` (what it needs), `example.json` and a preview frame. A class picks its kit from its subject (mapping in `engines/hyperframes/kits/subjects.json`, `common` is always available).

**Steps**
1. `script`, `criteria-check`: `claude -p --agent <agent>`; validate against schemas.
2. `route` (`scene-planner`) now writes `route.json` with, per scene: `templateId`, `slots` (validated against that template's `slots.schema.json`), `lines` it covers and `engine` (`html` default, `blender` only via a kit's 3D template, `aivideo` off). **`scene-specs` and per-scene `scene-writer` calls are retired** for template scenes.
3. **Custom scene fallback:** if no template fits, the route marks one scene `templateId: "custom"` with a reason; only then `scene-writer` runs for that scene. At most 1 custom scene per video; each one is logged in `.learnings/FEATURE_REQUESTS.md` so Claude turns repeats into new templates.
4. `voice`: ElevenLabs per line (`ELEVENLABS_API_KEY`, ids from `common/sound/voices/*.json`, model `eleven_v4`; the API returns word timings, keep them) → `voice/narration.wav`, `voice/timing.json`.
5. `build-scenes` is **deterministic, no AI**: copy the template, inject slots, timing and brand tokens → `scenes/scene-NN/`; `render` with the HyperFrames CLI.
6. `assemble`: ffmpeg concat + narration + music + captions (from word timings) → `video.mp4`, `thumb.jpg`, `captions.vtt`.
7. `qa`: ffprobe checks (criteria H1) + contact sheet → `criteria-reviewer`.
8. **Revisions:** `feedback-triage` → `revision-plan.json` (+ criteria proposals) → re-run only the listed stages as a new version. A note about a scene's look usually means a slot change, not a new script.

Until a kit lands, its subject's scenes use the stub render and the PR says so.

**Accept:** one real Arabic maths item renders end to end from the math kit in under 4 minutes and passes QA with 3 Claude calls (plus at most one custom scene); a timed change request produces a v2 that fixes it; one English item renders from the language kit.

### 6c. 3D and AI video
Blender headless (`$BLENDER_BIN -b -P engines/blender/render_scene.py -- <spec>`) for routes marked `blender`; the aivideo client only when a provider is enabled in Settings.

**Accept:** one physics or biology item with a 3D scene renders and passes QA, with 3D ≤ 40 % of its length.

## Phase 7 (later): S3
Implement `S3Storage` (aws-sdk-s3), a `school migrate-storage` command that copies local keys to S3 and switches `STORAGE_BACKEND`, and pre-signed URLs for the UI.

---

## Claude's deliverables (parallel to Codex)
| Needed by | Deliverable |
|---|---|
| Phase 2a | `page` block schema proposal (Codex owns the final types) |
| Phase 3 | done: `pipeline/curriculum/prompt.md` (with coverage), agent `curriculum-planner`, examples in `pipeline/curriculum/examples/` |
| Phase 6a | prompts for lesson page, practice and chapter review; page templates in `engines/pages/` with one sample of each; `common/brand/brand.json` |
| Phase 6b | prompts for script, criteria-check, route (template picker), scene-specs (custom only), feedback-triage; voices in `common/sound/voices/`; subject kits in `engines/hyperframes/kits/` (common + math first, then language, physics, chemistry, biology) |
| Phase 6c | Blender science kit in `engines/blender/kit/` (cell, bacteria, atom, organs, solar system) used through kit `blender:` templates |
