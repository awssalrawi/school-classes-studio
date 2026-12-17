# Agent rules (Claude and Codex). Same text as AGENTS.md; keep both identical.

Read these first, in order: `docs/PROJECT.md`, `docs/ARCHITECTURE.md`, `docs/WORKFLOW.md`. Read `docs/VIDEO_CRITERIA.md` before making or reviewing any video or practice file. Codex: your work list is `docs/BUILD_PLAN.md`.

## Rules
1. **Stay in this folder.** The project is self-contained. Never link or import from `salalem-video-studio` or any other project. If a skill or file is needed, copy it in and log where it came from in `CHANGELOG.md`.
2. **Keep the structure.** No new top-level folders. New things go where `docs/ARCHITECTURE.md` says. If a place is missing, update ARCHITECTURE.md in the same change.
3. **Own your lane.** Ownership is in `docs/WORKFLOW.md`. Change another agent's area only through a PR that the user reviews.
4. **Log every change** in `CHANGELOG.md`, newest first, tagged `[claude]` or `[codex]`.
5. **One branch and one PR per change.** Use `claude/<topic>` or `codex/<topic>`. Never push to `main` directly.
6. **No secrets.** Keys go in `.env.local`, which is never committed. Copy `.env.example`.
7. **Facts come from the school's book.** Every lesson, video and practice question is grounded in the uploaded textbook pages for that subject and grade. Never teach beyond or against the book. If the book is unclear, flag it; don't invent.
8. **Video criteria are the law.** Every video meets `docs/VIDEO_CRITERIA.md` (max 4 minutes, 2D by default, 3D only where the criteria allow). When the user gives feedback, add it to the criteria log the same day.
9. **Generated media is not committed.** Books, videos, practice files and the database live under `data/` (gitignored), behind the storage layer, until S3 is connected. Scratch goes in `data/work/`.
10. **Learn from mistakes.** Log corrections and insights in `.learnings/` (format at the top of each file). Promote a learning into a rule, a prompt or `VIDEO_CRITERIA.md` once it repeats.
11. **Skills:** Claude's are in `.claude/skills/`, Codex's in `.agents/skills/`. Each agent adds only to its own folder and logs where each skill was copied from.
