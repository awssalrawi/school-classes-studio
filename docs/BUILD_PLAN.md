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
| POST | `/api/items/:id/retry` | re-queue a failed or needs_review item at the front |
| POST | `/api/items/:id/feedback` | store feedback; notifies Claude's criteria step (Phase 6) |
| GET | `/api/activity` | what the AI is doing now + last 50 events |
| GET | `/api/criteria` | `docs/VIDEO_CRITERIA.md` rendered + version + feedback log |
| GET / PUT | `/api/settings` | nightly time, providers enabled, storage backend (read-only for now) |
| GET | `/media/*key` | serves local storage files (range requests for video) |

**Accept:** integration tests for create class → upload → plan save → approve → start; SSE test receives a progress event.

## Phase 3: Book ingest and curriculum planning
- Extract text per page with `pdftotext -layout` (poppler; document `brew install poppler` in README) and outline with `pdfinfo`/`lopdf` bookmarks. Save `pages/NNNN.txt` and `book-structure.json` (`[{level, title, pageStart, pageEnd, children}]`).
- Heading detection when there is no outline: numbered patterns (`الفصل`, `الوحدة`, `الدرس`, `Chapter`, `Unit`, `Lesson`, `1-2`, `١-٢`) plus `pdftotext -bbox-layout` font size. Keep it a pure function with tests on sample text.
- Call Claude: `claude -p --agent curriculum-planner` with `book-structure.json` path and class info; expect `plan.json` validated against `pipeline/schemas/curriculum-plan.schema.json`. Retry once on invalid JSON with the validation error.
  - **Claude:** `pipeline/curriculum/prompt.md` and the agent. Stub until then: one chapter per top heading, one part per second-level heading, one video per part plus one practice item per chapter.
- Store the draft plan; SSE event `plan_ready`.

**Accept:** a sample Arabic PDF and an English PDF (put small fixtures in `crates/school-core/tests/fixtures/`) produce a structure tree and a draft plan; Arabic text comes out in logical order.

## Phase 4: Scheduler and job runner
- `tokio-cron-scheduler` at `NIGHTLY_AT`. On fire, and on server start if last run was missed: for each `running` class (stable order by `started_at`), take the lowest-`ord` `queued` item, set `active`, run its pipeline. One class at a time. Never two items for one class on the same calendar night (track `last_run_date` per class).
- Pipeline runner executes stages from `pipeline/<stage>/stage.toml` (`kind = "claude" | "provider" | "engine" | "runner"`, `agent`, `inputs`, `outputs`, `timeoutSec`). Each stage writes to the item work folder, updates `jobs` and emits SSE. Resumable: a re-run skips stages whose outputs exist and validate.
- Failure: retry the stage once; then item → `failed` (retried at the front next night). Criteria QA failing twice → `needs_review`, move on.
- When the last item is `done`, class → `complete`.
- macOS helpers live in `crates/school-cli` (no new top-level folder): `school setup-launchd` (writes `~/Library/LaunchAgents/com.school-studio.server.plist`) and print the `sudo pmset repeat wakeorpoweron MTWRFSU 22:55:00` command for the user.
- Stub executors for every stage (write placeholder files, sleep 2 s) behind `PIPELINE_MODE=stub`, so the UI can be built and tested before real rendering exists.

**Accept:** with stub mode and the clock set to a test time, two running classes each get exactly one item done per "night"; killing the server mid-item and restarting resumes it; SSE shows stage progress.

## Phase 5: Dashboard UI (`apps/web`)
Stack: Vite, React 19, TypeScript, Tailwind, shadcn/ui, Motion, TanStack Query, React Router, lucide-react. Font: `Inter` for the UI, with `IBM Plex Sans Arabic` as the fallback for Arabic content (book titles, lesson titles, scripts).

**Look:** clean, lots of white space, blue primary (`--primary` ≈ `#2563EB`, hover `#1D4ED8`, tint `#EFF6FF`), neutral greys, rounded-2xl cards, soft shadows. Each subject gets an accent colour chip. Dark mode supported by shadcn tokens. **The dashboard is English only (LTR).** Arabic content inside it (subject names, lesson titles, scripts, practice files) is shown with `dir="auto"` so it reads right-to-left in place.

**Motion rules:** page and panel transitions 200–300 ms ease-out; list items stagger in (30 ms); the active item has a gentle pulsing ring and a live progress bar; status changes animate (queued → active → done with a check draw). Respect `prefers-reduced-motion`.

**Pages:**
1. **Overview** (`/`): KPI cards (classes running, videos done, items tonight, next run countdown to 23:00); "AI is working now" card (class, item, stage, percent, live); tonight's queue list; recent videos grid with thumbnails.
2. **School** (`/school`): grades 1–6 as cards grouped Intermediate / Preparatory; preparatory cards split Scientific | Literary; each shows its classes with progress rings. A small live dot marks where the AI is active. "New class" button per grade/branch.
3. **Class** (`/classes/:id`): header (subject, grade, branch, status, start/pause, run next now). Tabs:
   - **Curriculum:** chapters → parts → items as a collapsible tree. Done items are clickable (play / open file). The active item is highlighted with live stage progress. Queued items are greyed out and disabled, and the **next** one has a "Tonight" badge with its date. Failed / needs review show a red badge with Retry.
   - **Books:** upload (drag and drop), ingest status, detected heading tree.
   - **Plan editor** (before start, or for queued items after start): rename, reorder by drag, split/merge parts, add/remove items, change kind; Approve button.
   - **Timeline:** calendar of past and planned nights.
4. **Item** (`/items/:id`): video player with captions, script (with book page refs), criteria check results, stages log, practice file viewer/download, feedback box.
5. **Video Criteria** (`/criteria`): the rules grouped A–H, version, feedback log.
6. **Settings** (`/settings`): nightly time, providers (ElevenLabs ✓, AI video on/off), storage backend, Mac wake instructions.

**Accept:** Lighthouse accessibility ≥ 95 on Overview and Class pages; English UI with Arabic content rendering correctly inside it; with stub mode the full flow (create class → upload → approve → start → watch progress → play placeholder video) works without reloading.

## Phase 6: Real generation
Replace stubs stage by stage. Prompts and agents are **Claude**; executors and wiring are Codex.
1. `context` (runner): page texts for the item's `bookRefs` + titles and goals of the previous 3 items.
2. `script`, `criteria-check`, `route`, `scene-specs`: `claude -p --agent <agent>` with paths; validate outputs against schemas.
3. `voice`: ElevenLabs TTS per line with `ELEVENLABS_API_KEY` (voice ids from `common/sound/voices/*.json`), then concatenate and measure line timings into `voice/timing.json`.
4. `build-scenes` + `render`: HyperFrames CLI for html scenes; Blender headless (`$BLENDER_BIN -b -P engines/blender/render_scene.py -- <spec>`) for 3D scenes; aivideo client only if enabled.
5. `assemble`: ffmpeg concat + narration + music + burned or sidecar captions; outputs `video.mp4`, `thumb.jpg`, `captions.vtt`.
6. `qa`: ffprobe checks (criteria H1) + contact sheet → `criteria-reviewer`.
7. `practice`: `practice-writer` → Markdown → PDF (typst or wkhtmltopdf/Chrome headless with RTL CSS).
8. Feedback: saving feedback appends to a `feedback` row and queues a `criteria-update` Claude job that edits `docs/VIDEO_CRITERIA.md` on a `claude/criteria-<date>` branch for the user to approve.

**Accept:** one real Arabic Physics item and one English item render end to end under 4 minutes each and pass QA; one practice PDF renders correctly in RTL.

## Phase 7 (later): S3
Implement `S3Storage` (aws-sdk-s3), a `school migrate-storage` command that copies local keys to S3 and switches `STORAGE_BACKEND`, and pre-signed URLs for the UI.

---

## Claude's deliverables (parallel to Codex)
| Needed by | Deliverable |
|---|---|
| Phase 3 | `pipeline/curriculum/prompt.md`, agent `curriculum-planner`, `curriculum-plan` example |
| Phase 6 | prompts for script, criteria-check, route, scene-specs, practice, criteria-update; `common/brand/brand.json`; 2–3 lesson style cards in `common/styles/`; voices in `common/sound/voices/`; HyperFrames lesson templates in `engines/hyperframes/`; Blender science scene kit in `engines/blender/` |
