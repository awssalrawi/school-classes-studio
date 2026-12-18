# School Classes Studio: project description

## 1. Purpose
School Classes Studio turns a school's textbooks into a complete course: short lesson videos, each with a styled lesson page, plus practice and chapter-review pages, one item per subject per night, for intermediate and preparatory grades. The goal is that a student can learn the whole subject from these materials alone, with no other book, tutor or website. The owner sees the whole school on one dashboard, reviews every video before it counts as done, and asks for improvements that also raise the standard for every later video.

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
4. **The AI reads the book**: headings, sub-headings and sub-sub-headings, with page ranges. It proposes a **curriculum plan**, for example: *"This book becomes 8 chapters. Chapter 1 has 4 parts. Part 3 has 3 videos and 1 practice page."* It also shows a **coverage report**: every heading and page of the book is mapped to at least one item, so nothing the student needs is skipped.
5. **The user edits and approves** the plan (rename, merge, split, reorder, add or remove items).
6. **Start the class.** The approved plan becomes an ordered queue. Every night at **23:00** the studio makes the **next item** for every active class: a video with its lesson page, a practice page, or a chapter review. A part with 4 videos takes 4 nights.
7. **Review (every item).** A finished item is not "done" yet: it waits **In review**. The user watches the video and reads its lesson page, then either **Approves** it (now it is done and published) or **Requests changes**: writes what to improve, optionally pinned to a moment in the video ("at 1:20 the arrow points the wrong way") or a section of the page. The AI re-makes only what the notes touch (script, visuals, voice or page) as a new version, and it comes back to review. Versions are kept, so the user can compare v1 and v2.
8. **Notes raise the standard.** For each note the user can tick "apply to all future videos". The AI then proposes a rule change to `docs/VIDEO_CRITERIA.md`; the user accepts or edits it in the Criteria page, and every later item follows it.
9. **Dashboard.** The user sees the school tree, where the AI is working right now, a **Review inbox** (everything waiting for them), and for each class: done items (playable), the active item (live progress), items in review, and queued items (greyed out, with the next one highlighted).

## 4. Outputs
- **Video:** max 4 minutes, Arabic narration (English for the English subject), mostly 2D motion graphics, 3D only where the subject needs it (physics theory, biology such as bacteria or cells, chemistry molecules). Standards in `docs/VIDEO_CRITERIA.md`.
- **Lesson page (with every video):** a clean, self-contained HTML page that teaches the same lesson in full, so a student can study from it alone: goal, explanation in short sections, key terms, rules and formulas, diagrams, worked examples step by step, common mistakes, summary, and a quick self-check with hidden answers. Embeds the video at the top.
- **Practice page (per part):** 8–15 questions of mixed types, with instant checking for multiple choice and "show the solution" buttons with full worked solutions.
- **Chapter review page (per chapter):** a one-page summary of the chapter, a formula/term sheet, and a chapter test with answers, to prepare for school exams.
- All pages: Arabic right-to-left (English for the English subject), print-friendly, work offline from one file, blue house style. Standards in `docs/VIDEO_CRITERIA.md` §G.

## 5. Decisions so far (2026-12-17)
- Fully separate from Salalem Video Studio. Only the skills and agent setup were copied.
- Backend Rust; frontend React + TypeScript + shadcn/ui; blue as the main colour; smooth animation (Motion).
- Runs on the owner's Mac (Blender is there). The nightly job runs on the Mac, which must be awake at 23:00.
- Voice: ElevenLabs (key in `.env.local`). Optional AI video route later: Higgsfield or MiniMax.
- Storage: local disk under `data/` now; S3 later through the same storage interface.
- Books are text PDFs, so no OCR step.
- Dashboard language: English only.
- Repo: github.com/awssalrawi/school-classes-studio.
- (2026-12-18) Every item is reviewed by the user before it is done; change requests make a new version; notes can become criteria rules.
- (2026-12-18) Attachments are styled HTML pages (lesson, practice, chapter review), complete enough to study the subject end to end.

## 6. Open items
1. Pick the Arabic font for videos (must support Arabic and Latin).
2. Pick ElevenLabs voices: one Arabic, one English.
3. Pick the AI video provider (Higgsfield or MiniMax), or leave the route off.
4. ~~UI language~~ Decided 2026-12-17: the dashboard is English only. Video and practice content stays Arabic (English for the English subject).
5. ~~GitHub repo~~ Created 2026-12-17: `awssalrawi/school-classes-studio` (empty; Codex Phase 0 pushes the first commit).
