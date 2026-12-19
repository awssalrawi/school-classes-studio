# School Classes Studio

Turns school textbooks into short lesson videos (≤ 4 min) and practice files for Intermediate 1–3 and Preparatory 1–3 (Scientific and Literary), one item per class per night at 23:00, with a dashboard that shows the whole school and where the AI is working.

- What and why: `docs/PROJECT.md`
- How it's built: `docs/ARCHITECTURE.md`
- Video standard: `docs/VIDEO_CRITERIA.md`
- Code work list (Codex): `docs/BUILD_PLAN.md`
- Who owns what: `docs/WORKFLOW.md`

## Run locally

The Rust server provides the local API and the English dashboard. PDF extraction needs Poppler. Automatic planning needs Claude Code signed in on the server machine.

Use stable Rust with Cargo, rustfmt and Clippy, Node.js 24, pnpm 11.5.2 and Git LFS. From the repository root on a Mac, run

```sh
git lfs install --local
git lfs pull
brew install poppler
claude auth status
test -f .env.local || cp .env.example .env.local
pnpm install --frozen-lockfile
./start.sh
```

Open [School Classes Studio](http://127.0.0.1:4600). The launcher builds the web app, then the server reads `.env.local`, migrates SQLite and serves the app, API and media on the loopback interface. Set `SERVER_PORT` in `.env.local` or override it for one run with `SERVER_PORT=4700 ./start.sh`. Press Ctrl+C to stop.

Keep secrets in `.env.local`. Never commit it or `.env`.

## Dashboard

Use **New class** to add a subject. Upload its textbook in **Books**, check the draft in **Plan editor**, then save any edits before approving. The coverage bar measures the saved draft. Every page must be assigned or explicitly skipped. Start the class from **Curriculum**. The timeline projects one remaining item per night from the next slot while the class can run.

For local development, start the API at its default port and run `pnpm -C apps/web dev` in another terminal. Vite proxies `/api` and `/media` to the server. The production dashboard uses same-origin links, a live event stream and local fonts.

With Chrome and Poppler installed, run the isolated browser check from the repository root.

```sh
cargo build --locked -p school-server
pnpm build
pnpm -C apps/web test:flow
```

The test uses the synthetic Arabic PDF, a temporary planner double and a separate stub server under `data/work/`. It checks the live review cycle, timed and section notes, version comparison, approval, criteria proposals and settings. Stub previews have a four-minute time selector for notes. Playback, captions and real thumbnails require generated media.

## Book ingest and curriculum planning

Upload a text PDF to a draft class. The server queues a background job and resumes interrupted jobs on startup. It saves UTF-8 text in `pages/NNNN.txt` and headings in `book-structure.json` under the PDF storage key without its `.pdf` suffix. It looks for printed contents in the first 12 pages, then falls back to PDF bookmarks and finally to Arabic and English heading patterns and relative font sizes. It checks lesson titles within three pages of the printed number to account for front matter. Ingest requires a text layer and does no OCR. On Linux, install `poppler-utils`.

Poppler renders every page at 150 DPI under `books/<bookId>/images/NNNN.png` in the configured storage root. The images preserve figures and superscripts. When available, `books/<bookId>/toc.txt` identifies the contents images and includes the normalized text. The planner can check ambiguous Arabic spellings against those images.

The server runs `claude -p --agent curriculum-planner` with the class details, outlines, contents, page text and images for the class’s books. Only upload material you can share with Claude. Temporary inputs and outputs live under `data/work/`. The server validates both files and retries invalid output once. It saves the draft and coverage together, then sends `plan_ready` through `GET /api/events`. Read the result at `GET /api/classes/{id}/plan`. For `ingest_failed`, check the server log and `GET /api/classes/{id}/books` for job status and any extracted headings.

The standard tests use a local planner double. Run `cargo test --locked -p school-server --test api live_planner -- --ignored --nocapture` to send the two synthetic fixtures through the signed-in agent. This uses your Claude account.

To check the local Intermediate 1 maths PDF at `data/books/كتاب الرياضيات اول متوسط.pdf`, run `cargo test --locked -p school-server --lib real_maths_book -- --ignored`. This test stages the book under `data/work/`, verifies page ranges and all 196 PNGs, and removes its temporary files. It runs without Claude or changes to the school database.

## Local API

Use `GET /api/school` to find a branch. The complete integration examples are in [api.rs](crates/school-server/tests/api.rs). Run them with `cargo test -p school-server --test api`. Tests use temporary storage, databases and copies of the criteria file under `data/work/`.

1. Create a class with `POST /api/classes` and upload a PDF in multipart field `file` to `POST /api/classes/{id}/books` (128 MiB request limit). The server reads the page count and queues ingest.
2. Send the full draft tree to `PUT /api/classes/{id}/plan`. Each save creates a snapshot with server-assigned IDs. Use `chapters[].parts[].items[]`, with a title on each node and `kind`, `goal` and `bookRefs` on items. Each reference has `bookId`, inclusive `pageStart` and `pageEnd`, and an array of headings in `headingPath`. Supply `order` or use array order.
3. Inspect `GET /api/classes/{id}/coverage`. Map gaps to items or include intentional omissions in the draft's `skippedRanges` array using `bookId`, `pageStart` and `pageEnd`. POST to `/api/classes/{id}/plan/approve` to freeze the latest complete draft, then `/api/classes/{id}/start` to assign one local date per night.
4. With generation enabled, wait for the nightly slot or POST to `/api/classes/{id}/run-next` for a manual run. Watch the stage events and open `GET /api/reviews/inbox` when `review_ready` arrives. Manual requests wait for the runner to finish.
5. Use `POST /api/items/{id}/request-changes` with `{"notes":[{"text":"Adjust timing","atSec":12.5,"applyToAll":true}]}`. A note can use a page `section` instead of a time. POST to `/api/items/{id}/regenerate-now`, compare `GET /api/items/{id}/versions`, then POST to `/api/items/{id}/approve`. Both decisions accept an optional `versionId` to guard against stale reviews. Only approval publishes the version's outputs.

Once a class is running or paused, `PATCH /api/classes/{id}/plan` accepts the ordered array of all unstarted queued items with `id`, `title`, `goal` and `kind`. Each item must remain in its part. The server keeps the dates of the original slots, preserves coverage and rejects stale membership. Structural changes and page edits belong to the draft.

The stub uses the original text of each global note as an editable proposal. Accepting a proposal via `POST /api/criteria/proposals/{id}` updates the local `docs/VIDEO_CRITERIA.md` with a rule, version bump and feedback entry. This does not commit the file. Rejection leaves the document unchanged.

Watch `curl -N http://127.0.0.1:4600/api/events` for JSON events. `GET /api/activity` returns active items and the latest 50 events since server start. `PUT /api/settings` accepts `nightlyAt`, `reviewBacklogLimit` and `aiVideoEnabled`. Provider availability and storage backend are read-only. Deleting a non-running class removes its database records and leaves files on disk.

## Nightly runs

Choose a mode in `.env.local` and restart the server. Leave `PIPELINE_MODE` empty to disable scheduled and manual item generation. Book ingest and curriculum planning still use Poppler and Claude Code.

- `PIPELINE_MODE=video` enables the Phase 6b video stages alongside the page pipeline. See the setup below. Running a class in this mode can use paid ElevenLabs speech synthesis and Claude Code.
- `PIPELINE_MODE=pages` enables Phase 6a. Use a signed-in `claude` on PATH. The page agents receive assigned textbook text and images, prior goals, approved material and any feedback. This uses your Claude account. Video generation and feedback routing remain stubbed. A video item shows its lesson alongside a placeholder video. Missing writers, prompts, checks or templates produce labelled fallbacks.
- `PIPELINE_MODE=stub` runs the full placeholder workflow without calling the page agents. Each stage takes about two seconds.

Stage limits in `pipeline/*/stage.toml` are in seconds. Override one in `.env.local` using uppercase letters and underscores, for example `STAGE_TIMEOUT_PAGE_CHECK=360` for a long chapter. Use a positive integer. A timed-out attempt fails and retries once. Each job log includes the selected limit, stdout and stderr. Treat these logs as private because they can contain book text or feedback.

With the page templates installed, preview a JSON page from the project root using `cargo run --locked -p school-cli -- render-page engines/pages/samples/lesson.sample.page.json data/work/lesson.html`. Open the resulting file offline or print to PDF from the browser.

The default is 23:00 Mac local time. Set `NIGHTLY_AT=HH:MM` before startup or update `nightlyAt` with `PUT /api/settings`. A saved setting takes precedence. The scheduler checks the local minute, catches up the latest missed slot on startup or wake, and processes running classes one at a time in start order. It records the slot date before work starts. A backlog skip also uses that slot.

- A ready revision goes first, even when the inbox is full. Otherwise, at `reviewBacklogLimit` (default 5) the class emits `night_skipped` with status `review_backlog`. Once below the limit, failed items take priority over new items at the next slot.
- Explicit manual runs are separate from the automatic nightly allotment. A paused class allows an explicit revision. Only approval marks the item done, and the last approval completes the class.
- See `GET /api/items/{id}` for job history, progress and log keys. Restarting resumes the same work directory, verifies the files and reuses valid stages. After two execution failures the item waits for retry. A second criteria or QA rejection sends warnings to the review inbox.
- A timed note with stub feedback routing selects voice, assembly, QA and publish. Section notes select page work. General feedback starts with the script for a video. The runner reads `revision-plan.json` and copies unchanged files into the next version.

### Phase 6b video setup

Install `ffmpeg` and `ffprobe` and put the HyperFrames CLI on PATH (tested with `npm install -g hyperframes@0.10.50`). Alternatively set `HYPERFRAMES_BIN` to its absolute executable path. Sign in to Claude Code. Set `PIPELINE_MODE=video` and `ELEVENLABS_API_KEY` in `.env.local` and restart. Keep keys out of voice files. Each `common/sound/voices/{ar,en}.json` needs `language` and `voiceId`. The runner requests `eleven_v4` with timestamps. Supply `common/sound/music/bed.mp3` for optional background music.

Script and criteria stages use their own `pipeline/<stage>/prompt.md` when present. Missing prompts, voices and templates can leave some stages on stubs. Missing kits yield a placeholder video. Invalid slots for an installed kit fail the route. Each live stage uses the same timeout, retry, checkpoint and version policy as page generation. See [the stage contracts](docs/ARCHITECTURE.md#3-pipeline-for-one-item) for the kit format.

### Phase 6c scene engines

Use the video setup above. Set `BLENDER_BIN` in `.env.local` to the Blender executable. Mixed renders use `blenderTimeoutSec` (three hours) unless `STAGE_TIMEOUT_RENDER` is set. Missing science models produce a stub and review warning. See [the kit contract](docs/ARCHITECTURE.md#phase-6c-scene-engines).

AI video is off by default. To allow paid real-world b-roll, set `MINIMAX_API_KEY` in `.env.local`, restart Studio and turn on **Settings → AI video via MiniMax**. Turning it off stops new requests. It cannot cancel a job already submitted. No key is returned by the settings API.

To test the compositor with a temporary motion fixture, export `BLENDER_BIN` and put HyperFrames, FFmpeg and ffprobe on PATH. Run `cargo test -p school-server --lib physics_composite_and_qa -- --ignored`. This uses a test tone and no paid calls.

### Optional macOS login agent

Run these commands from the project root after configuring `.env.local`. The CLI writes `~/Library/LaunchAgents/com.school-studio.server.plist` for the prebuilt server next to the CLI. It does not load the agent or change the Mac’s power schedule.

```sh
pnpm build
cargo build --workspace --locked
target/debug/school setup-launchd
plutil -lint ~/Library/LaunchAgents/com.school-studio.server.plist
```

Stop any foreground server before loading the agent. The agent starts at login, restarts the server if it exits, and writes logs under `data/work/`. Rebuild the web app and server after updates.

```sh
launchctl bootstrap "gui/$(id -u)" ~/Library/LaunchAgents/com.school-studio.server.plist
# To stop and unload it
launchctl bootout "gui/$(id -u)/com.school-studio.server"
```

For the default slot, the CLI prints the following optional wake command. Check `pmset -g sched` first because a repeating wake replaces the existing repeating wake schedule. Choose a wake time before your slot if you changed it.

```sh
sudo pmset repeat wakeorpoweron MTWRFSU 22:55:00
```

## Core data

Run `cargo run --locked -p school-core --example migrate` from the repository root to create or update `data/school.db` without starting the server. This applies the embedded migrations and prints the counts of grades and branches. Running it again preserves existing data.

`school_core::db::open(path)` applies the same migrations before returning a SQLite pool. `LocalStorage::from_env()` reads `STORAGE_ROOT` from the process environment, defaulting to `data/`. Store relative keys such as `outputs/g5/scientific/physics/ch01/p03/item-0007/video.mp4`. The database and `work/` are reserved. The `/media/` route streams objects under `books/` and `outputs/` and supports single byte ranges. The `s3` feature currently returns an unsupported-operation error.

After editing `domain.rs` or `pages.rs` in `crates/school-core/src/`, run `cargo run --locked -p school-core --example export_types`. Commit the generated JSON schemas in `pipeline/schemas/` and TypeScript declarations in `apps/web/src/types/generated/` together. CI regenerates them to check for changes.

## Local checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features --locked -- -D warnings
cargo build --locked
cargo test --workspace --all-features --locked
pnpm -C apps/web lint
pnpm -C apps/web typecheck
pnpm build
```

## Later phases

Rendering will need FFmpeg (`brew install ffmpeg`) and Blender at `BLENDER_BIN`. Keep the Mac awake at the scheduled time for on-time runs. See [Scheduling](docs/ARCHITECTURE.md#5-scheduling).
