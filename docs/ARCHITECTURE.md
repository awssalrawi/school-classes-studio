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
│   ├── blender/                    # 3D science scenes (Python run inside Blender)
│   └── aivideo/                    # optional Higgsfield / MiniMax clips (off until chosen)
├── common/                         # shared by every video
│   ├── brand/                      # brand.json (blue palette), fonts/, logo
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
                     └─ Item (video | practice), ordered
```
- **Item** keeps: `kind`, `title`, `bookRefs` (book id + page range + heading path), `order`, `status`, `scheduledFor`, `outputs`, `attempts`, `criteriaVersion`.
- **Item status:** `queued` → `active` → `done`, or `failed` (retried next night) or `needs_review` (auto-QA failed twice). Only one item per class is `active` at a time.
- **Class status:** `draft` (no approved plan) → `ready` (plan approved) → `running` (started) ⇄ `paused` → `complete`.

## 3. Pipeline for one item
Every stage writes its files into the item's work folder `data/outputs/<grade>/<branch>/<class>/<chapter>/<part>/<item>/` and the runner tracks progress in the DB (stage, percent, log).

| # | Stage | Executor | Writes |
|---|---|---|---|
| 1 | context | runner | `context.json` (the item's book pages as text, heading path, previous items' summaries) |
| 2 | script | claude (`lesson-scripter`) | `script.json` (hook, lines, on-screen text, visual notes; ≤ 4 min) |
| 3 | criteria check | claude (`criteria-reviewer`) | `criteria-check.json` (pass/fail per rule; fail → one rewrite) |
| 4 | route | claude (`scene-planner`) | `route.json` (html default; blender or aivideo only where criteria allow) |
| 5 | scene specs | claude (`scene-writer`) | `scenes/scene-NN.spec.json` |
| 6 | voice | ElevenLabs | `voice/lines/*.mp3`, `voice/narration.wav`, `voice/timing.json` |
| 7 | build scenes | codex or claude | `scenes/scene-NN/` |
| 8 | render | hyperframes / blender / aivideo | `renders/scene-NN.mp4` |
| 9 | assemble | ffmpeg | `video.mp4`, `thumb.jpg`, `captions.vtt` |
| 10 | QA | claude (`criteria-reviewer`) + ffprobe | `qa.json` (duration ≤ 240 s, audio levels, contact sheet check) |
| 11 | publish | runner | moves final files to storage, marks the item `done` |

A **practice** item runs: context → `practice-writer` → criteria check → render to `practice.md` and `practice.pdf` → publish.

## 4. Book ingest
1. Store the PDF under `data/books/<class>/`.
2. Extract text per page (`pdftotext -layout`, poppler) and the PDF outline (bookmarks) when present.
3. Detect headings (outline first; else font-size and numbering heuristics) into `book-structure.json`: tree of headings with page ranges.
4. `curriculum-planner` (Claude) turns the structure into a draft `CurriculumPlan`: chapters, parts, items, each item with its page range and a one-line goal.
5. The user edits and approves in the UI. Approval freezes a plan version; edits after start apply only to queued items.

## 5. Scheduling
- `school-server` runs a scheduler (tokio-cron) at `NIGHTLY_AT` (default 23:00, Mac local time). For each `running` class it takes the first `queued` item and runs its pipeline. Classes run one after another (render is the bottleneck), in a stable order.
- A missed night (Mac asleep or off) runs on next start; it never makes two items for one class in one night.
- macOS: a `launchd` agent keeps the server running; `pmset repeat wakeorpoweron MTWRFSU 22:55:00` wakes the Mac. Setup steps live in README.
- Manual controls: run next item now, pause/resume class, retry failed item.

## 6. Storage
`Storage` trait in `school-core` with `put`, `get`, `url`, `list`, `delete`. `LocalStorage` (under `STORAGE_ROOT`) now; `S3Storage` later, chosen by `STORAGE_BACKEND`. The DB stores storage keys, never absolute paths.

## 7. Tech
- Rust: axum, tokio, sqlx + SQLite (`data/school.db`), serde, schemars + ts-rs, tokio-cron-scheduler, tracing.
- AI stages: headless Claude Code (`claude -p --agent <name>`) on the owner's subscription, run from the project root so `.claude/agents` and skills load.
- UI (English only): Vite, React 19, TypeScript, Tailwind, shadcn/ui, Motion (Framer Motion), TanStack Query, React Router, lucide-react. Live updates over SSE.
- Video: HyperFrames (2D), Blender (3D), ffmpeg (assembly). Python only inside Blender.
