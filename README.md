# School Classes Studio

Turns school textbooks into short lesson videos (≤ 4 min) and practice files for Intermediate 1–3 and Preparatory 1–3 (Scientific and Literary), one item per class per night at 23:00, with a dashboard that shows the whole school and where the AI is working.

- What and why: `docs/PROJECT.md`
- How it's built: `docs/ARCHITECTURE.md`
- Video standard: `docs/VIDEO_CRITERIA.md`
- Code work list (Codex): `docs/BUILD_PLAN.md`
- Who owns what: `docs/WORKFLOW.md`

## Setup (Mac)
1. `cp .env.example .env.local` and fill in keys (ElevenLabs is already set if this folder was made by Claude).
2. `brew install poppler ffmpeg git-lfs` and `git lfs install`.
3. Blender installed at `BLENDER_BIN`.
4. Build and run steps arrive with BUILD_PLAN Phase 0 (`./start.sh`).
5. To make the nightly run happen, the Mac must be awake at 23:00: `sudo pmset repeat wakeorpoweron MTWRFSU 22:55:00`.
