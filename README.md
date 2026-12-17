# School Classes Studio

Turns school textbooks into short lesson videos (≤ 4 min) and practice files for Intermediate 1–3 and Preparatory 1–3 (Scientific and Literary), one item per class per night at 23:00, with a dashboard that shows the whole school and where the AI is working.

- What and why: `docs/PROJECT.md`
- How it's built: `docs/ARCHITECTURE.md`
- Video standard: `docs/VIDEO_CRITERIA.md`
- Code work list (Codex): `docs/BUILD_PLAN.md`
- Who owns what: `docs/WORKFLOW.md`

## Run locally (Phase 0)

The Rust server serves an English placeholder page. No provider keys or media tools are needed yet.

Use stable Rust with Cargo, rustfmt and Clippy, Node.js 24, pnpm 11.5.2 and Git LFS. From the repository root on a Mac, run

```sh
git lfs install --local
git lfs pull
test -f .env.local || cp .env.example .env.local
pnpm install --frozen-lockfile
./start.sh
```

Open [School Classes Studio](http://127.0.0.1:4600). The launcher builds the web app, then the server reads `.env.local` and serves only `apps/web/dist` on the loopback interface. Set `SERVER_PORT` in `.env.local` or override it for one run with `SERVER_PORT=4700 ./start.sh`. Press Ctrl+C to stop.

Keep secrets in `.env.local`. Never commit it or `.env`.

## Local checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo build --locked
cargo test --workspace --locked
pnpm -C apps/web lint
pnpm -C apps/web typecheck
pnpm build
```

## Later phases

Book ingestion and rendering will need Poppler and FFmpeg (`brew install poppler ffmpeg`) and Blender at `BLENDER_BIN`. The nightly scheduler will need the Mac awake at 23:00. See [Scheduling](docs/ARCHITECTURE.md#5-scheduling).
