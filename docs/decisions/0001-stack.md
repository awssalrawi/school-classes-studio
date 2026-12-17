# 0001 Stack

Status: accepted (2026-12-17)

- Backend: Rust (axum, tokio, sqlx/SQLite). Requested by the user.
- Frontend: React + TypeScript + Vite with shadcn/ui (Radix + Tailwind) and Motion for animation. The user asked for shadcn/ui or something better; shadcn/ui stays because it gives clean, accessible components we own as source, supports RTL, and pairs well with Motion. Alternatives considered: Mantine (heavier theming, less custom look), HeroUI (nice motion but less control).
- Main colour: blue.
- Runs locally on the owner's Mac; storage local now, S3 later behind a trait.
