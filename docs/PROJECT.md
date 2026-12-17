# School Classes Studio: project description

## 1. Purpose
School Classes Studio turns a school's textbooks into a steady stream of short lesson videos and practice files, one item per subject per night, for intermediate and preparatory grades. The owner sees the whole school on one dashboard: what is done, what the AI is making now, and what comes next.

## 2. The school
| Stage | Grades | Branches |
|---|---|---|
| Intermediate (المتوسطة) | 1, 2, 3 | one general track |
| Preparatory (الإعدادية) | 1, 2, 3 | Scientific (علمي) and Literary (أدبي), each with its own subjects |

Grades are numbered 1–6 in the app (Intermediate 1 = grade 1 … Preparatory 3 = grade 6), and shown with their Arabic names.

## 3. The user flow
1. **Open a grade** (and, for preparatory, a branch).
2. **Create a class**: one subject taught in that grade, for example "Physics, Preparatory 2 Scientific". Subjects include Arabic, English, Math, Physics, Chemistry, Biology, Islamic Education, Social Studies and others; the user names them.
3. **Upload the book(s)** the school uses for that class (text PDFs).
4. **The AI reads the book**: headings, sub-headings and sub-sub-headings, with page ranges. It proposes a **curriculum plan**, for example: *"This book becomes 8 chapters. Chapter 1 has 4 parts. Part 3 has 3 videos and 1 question-and-answer practice file."*
5. **The user edits and approves** the plan (rename, merge, split, reorder, add or remove items).
6. **Start the class.** The approved plan becomes an ordered queue. Every night at **23:00** the studio makes the **next item** for every active class: a video or a practice file. A part with 4 videos takes 4 nights.
7. **Dashboard.** The user sees the school tree, where the AI is working right now, and for each class: done items (playable), the active item (live progress), and queued items (shown greyed out, with the next one highlighted).
8. **Feedback.** The user watches a video and leaves notes. Notes become rules in `docs/VIDEO_CRITERIA.md`, so every later video gets better.

## 4. Outputs
- **Video:** max 4 minutes, Arabic narration (English for the English subject), mostly 2D motion graphics, 3D only where the subject needs it (physics theory, biology such as bacteria or cells, chemistry molecules). Standards in `docs/VIDEO_CRITERIA.md`.
- **Practice file:** questions and answers for one part, based only on the book pages of that part. Delivered as Markdown and PDF.

## 5. Decisions so far (2026-12-17)
- Fully separate from Salalem Video Studio. Only the skills and agent setup were copied.
- Backend Rust; frontend React + TypeScript + shadcn/ui; blue as the main colour; smooth animation (Motion).
- Runs on the owner's Mac (Blender is there). The nightly job runs on the Mac, which must be awake at 23:00.
- Voice: ElevenLabs (key in `.env.local`). Optional AI video route later: Higgsfield or MiniMax.
- Storage: local disk under `data/` now; S3 later through the same storage interface.
- Books are text PDFs, so no OCR step.
- Dashboard language: English only.
- Repo: github.com/awssalrawi/school-classes-studio.

## 6. Open items
1. Pick the Arabic font for videos (must support Arabic and Latin).
2. Pick ElevenLabs voices: one Arabic, one English.
3. Pick the AI video provider (Higgsfield or MiniMax), or leave the route off.
4. ~~UI language~~ Decided 2026-12-17: the dashboard is English only. Video and practice content stays Arabic (English for the English subject).
5. ~~GitHub repo~~ Created 2026-12-17: `awssalrawi/school-classes-studio` (empty; Codex Phase 0 pushes the first commit).
