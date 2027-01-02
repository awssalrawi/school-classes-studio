# Changelog

Newest first. Tag each entry `[claude]` or `[codex]`, and name the PR when there is one.

## 2027-01-02 [claude] New النور opening for every video, and a small logo on pages
- Awss found the brick logo very weak for an AI school and approved the new opening for all videos. `engines/blender/logo_intro.py`: a spark wakes an AI network, glowing blocks write النور from right to left, and the spark lands as the dot of the ن and lights the finished letters. It lasts 4 s (was 2.4 s) and the script also makes the sound.
- Runner (Codex area, for review): the assemble stage uses the opening's own sound instead of the chime, and brightens the last 0.25 s into the lesson's page colour. `INTRO` is 4 s, the QA sheet looks at 3.3 s and 5.6 s, and the assemble stage may take 40 minutes because the first render needs about 12. Later videos reuse the clip.
- `common/brand/logo-small.svg`: the same look for pages. The page template shows it in the header of lesson, practice and review pages, and in blue when printed.
- Criteria v9: B1 changed, G8 added. Feedback triage is told how long the opening of the reviewed version is, so timed notes on older videos still land on the right line.

## 2027-01-02 [claude] Reviews no longer cut explanations
- Awss on the mental maths video v3: the line saying 18 + 12 gives an easy number is gone. The script checker had counted about 309 words where there were 281, so three reasons were cut to meet a limit that was never broken.
- Runner (Codex area, for review): the program counts words and seconds for the script check, and lists every spoken line that changed or went missing since the last version. A revision can reuse recordings from any earlier version, not only the last.
- Criteria v8: R5 (a new version keeps what the last one taught), M8 and M1 (reasons are never cut), H3 and M10 brought up to date. Script, criteria-check and QA prompts follow.
- Chalk strokes a little thinner, still solid. `bar-model`: `total.labelAt`.

## 2027-01-02 [claude] Studio no longer stuck on "Loading…"
- Dashboard (Codex area, for review): each open tab held one of the six connections a browser allows per site, so with six tabs every new page waited forever. A hidden tab now closes its live-updates connection and reconnects when it is shown. `tests/flow.mjs` opens eight tabs to cover it.
- `story`: the first card comes in with its caption's word, so a scene no longer shows a title alone while the voice leads up to the number. `bar-model`: parts that swap or get a bracket are all on the board before it moves, and part widths can follow the true ratio of their numbers.
- Runner (Codex area, for review): when an automatic rewrite fails, the last good version goes to review with its warnings instead of failing the item.

## 2027-01-02 [claude] The Studio fixes its own warnings, and solid chalk
- Awss's review of the mental maths video: the chalk is too light, and the Studio lists warnings instead of fixing them.
- Runner (Codex area, for review): a failed script, video or page check is corrected and checked again up to three times instead of once; the count survives a restart. `context.json` holds `nextLesson` for the end card. The QA sheet shows the logo, the hook, a frame every 8 s and the end card, with their times, and QA also gets the script and word timing. A revision keeps the recording of every line whose words did not change. Repeated warnings are listed once.
- Review screen (Codex area, for review): remarks about the printed book are folded away from the warnings.
- New `pipeline/qa/prompt.md`: report only what a frame or slot shows, with the exact fix. Script, route, criteria-check and page-check prompts updated (next lesson, shapes only for a rule said before any example, at most 3 book remarks).
- Chalk: solid lines, filled digits and less grain in `kits/_base`, so in every board template.
- Templates: no built-in headings (مثال, الخلاصة, تحقق من فهمك, في هذا الدرس). `story` waits for its word with one group too. `bar-model` can show a rule without numbers: parts that trade places (`swapAt`) and a bracket that moves (`brackets`).

## 2027-01-02 [claude] Book exercise numbers on pages
- Awss's review of the maths pre-test page: the (أ) (ب) labels conflict with the book. Pages now show the book's own exercise number in a blue box, written `[[7]]` in the page JSON and drawn by `engines/pages/page.js` and `page.css`. The page's own question count is hidden where they are used.
- Criteria v7: G7 added. The practice, lesson page, review and page-check prompts follow it.

## 2027-01-01 [claude] Script lines always name a page
- The first run of item 2 (mental maths, p. 8) failed twice at the script stage with "Unassigned page": `pipeline/script/prompt.md` allowed `[]` on `end` lines, but the runner requires a page on every line. The prompt now asks for the item's own page there.
- First build of item 2 drew chicks as cardboard boxes and showed the properties with letters the book does not use, one of them wrongly (a bar `a = b + c` beside `a × (b + c)`). Route prompt: general rules use the numbers of a book example, and a bar's whole is the sum of its parts.
- `story`: new `chick` icon, up to 20 icons so small groups show their exact number, captions wrap. `bar-model`: part labels are larger and optional, and the total can appear on its word (`total.at`).

## 2026-12-20 [claude] Maths text on a chalkboard
- Awss wants maths explained on an old-style blackboard (VIDEO_CRITERIA v4, M9). A shared chalkboard theme in `kits/_base`: green slate with wooden frame and chalk tray, chalk grain filter, Ruqaa handwriting for Arabic, chalk print for numbers and KaTeX, and text that is written in its reading direction with a chalk stick instead of fading in.
- On the board: `equation-build`, `worked-example`, `move-term`, `balance-scale`, `bar-model`, `number-line`, `table`. `story` and the common scenes keep the light blue style.
- Templates use new theme variables instead of hard-coded colours (`--surface`, `--hi-bg`, `--unk-bg`, `--unk-ink`, `--plate`, `--jump`, `--on-fill`, `--shadow`), so the blue look is unchanged.
- Fonts vendored from Google Fonts (SIL OFL 1.1) into `crates/school-core/assets/fonts/`: Aref Ruqaa 400/700 (Arabic and Latin subsets) and Cabin Sketch 700; `build.rs` adds them to `fonts.css`.
- Look adapted, not copied, from the chalkboard style in kevinbadi/claude-motion-faceless-skills (MIT): grain-filled strokes, dust halo, chalk stick, frame and tray. No skill installed: that pack and Chalkboard (nicglazkov, Manim) draw text letter by letter or use another stack, which breaks Arabic joining here.

## 2026-12-20 [claude] Arabic voice: The Arabic Coach
- Awss compared 8 voices on the same maths line (3 Iraqi women, MSA, Gulf, an Iraqi man and Razan) and picked The Arabic Coach (gMB389pj77Qe5nErWNjd, female, MSA). `common/sound/voices/ar.json` now uses it; tempo 0.92, pause 0.7 s and stability 0.8 stay. Asmaa is the alternate.

## 2026-12-21 [claude] النور logo, "jid", moving terms and negative numbers
- Awss's review of lesson 1-4 v8. Criteria v6: B1 (logo opening) changed, M12 (remind before using an old skill) added.
- `common/brand/logo.svg`: the النور wordmark in Naskh (Noto Naskh Arabic Bold outlines, OFL), with a sun as the dot of the ن. `engines/blender/logo_intro.py` builds it as 3D brick letters that push out of a wall (Awss chose the brick style and the font).
- Runner (Codex area, for review): the assemble stage puts the 2.4 s logo opening and its chime before scene 1, and shifts captions and poster. Blender renders the opening once and the clip is reused. A pronunciation rule written with vowels matches only that exact word.
- `ar.json`: جِدْ is sent with a comma, because the voice sometimes added a vowel ("jiddu").
- number-line: crowded numbers are thinned out so they stay readable, and a jump has an arrowhead.
- move-term: the other terms make room while the moving term crosses above them, and its sign changes over the equals sign. It used to land on top of the other number.

## 2026-12-21 [claude] Spelling for مزارع and empty scene slots
- `common/sound/pronunciation/ar.json`: مزارع is said as مُوزارِع (sample 3; Awss still to confirm by ear).
- Runner (Codex area, for review): optional slots written as `null` are dropped from the route, so the route stage no longer fails on them. The route prompt asks to leave them out.
- Blackboard: a step made of a formula and a note is written part by part, so formulas always run left to right (they were written backwards in Arabic scenes).
- Templates: equation-build fits four steps on the board and puts single symbols (= + - ?) side by side, large; bar-model's total can be a value with its unit (`36 kg`) and no label; the end card says الدرس التالي like the voice.

## 2026-12-21 [claude] Voice pace, word-timed pictures, matching screen text, pronunciation
- Awss's review of lesson 1-4 v6. Criteria v5: M1 is now a speaking rate, and M10 (screen words are voice words) and M11 (pictures on their word) are new.
- Runner (Codex area, for review): `wordsPerSec` in the voice file sets the speed for any voice after measuring it; `common/sound/pronunciation/<language>.json` respells words before speech; the route is checked for screen words the voice does not say, rewritten once, then flagged.
- Templates: `at()` takes a word (`L02:الإناث`), `when()` times items that share a line by their own word, and `cue()` times the story question. Slot schemas accept the word form.

## 2026-12-20 [claude] Better maths videos from Awss's first review
- Criteria v3: new section M for maths (slow pace, calm voice, no subtitles, pronunciation, introduced examples, 2D shapes, the sign change across `=`, every step explained). Script, criteria-check and route prompts follow it.
- Four new maths templates: `story`, `bar-model`, `balance-scale` and `move-term`. Existing templates no longer start empty, and the small text is larger.
- Arabic voice is now Asmaa (calm, female, MSA) at 0.92 speed (0.85 was too slow for Awss) with a pause after each line. Razan stays as the alternate.
- Runner changes (Codex area, for review): voice `settings`, `tempo` and `pauseSec`; `pauseSec` on script lines; `kit.json` subtitles switch; plain text in captions instead of `$…$`; poster taken about 3 s in instead of the first frame.
- After the first remake: fixed a clipped story title, small text and reversed units in the templates, and lowered the loudness peak target so the encoded sound stays under -1 dBTP.
- Maths word range is now 210–260: The Arabic Coach speaks about 15 % slower than Asmaa, and lesson 1-4 ran to 4:35 with the old range.
- Lesson 1-4 was remade end to end with these changes. Video and page checks passed (237.8 s).

## 2026-12-19 [claude] Sky blue palette
- Awss asked for a lighter, sky-like blue that is easier on the eye (pushed straight to main at Awss's request). Primary #0284C7, dark #0369A1, tint #E0F2FE, background #F5FAFF in `common/brand/brand.json`, `engines/pages/` (CSS, template default, samples), the maths kit table highlight, the renderer default accent and the dashboard theme (`apps/web/src/style.css`, subject palette).
- Text contrast: #0284C7 is 4.1:1 on white (AA for large and bold text); body text and links use #0369A1 (5.9:1).

## 2026-12-19 [claude] Common and maths scene kits
- `engines/hyperframes/kits/`: 6 common templates (hook-question, goal, key-term, recap, check-question, end-card) and 4 maths templates (equation-build, worked-example, number-line, table), each with `scene.html`, `template.json`, `slots.schema.json` and `example.json`. All 10 render with HyperFrames 0.10.52 from their examples (Arabic RTL, KaTeX, offline fonts).
- `_base/` holds the shared look and helpers; `sync_base.py` copies it into every scene. `preview.py` renders a template without the pipeline. `subjects.json` maps subjects to kits. `engines/hyperframes/README.md` documents the data contract and template rules.
- Small runner change (Codex area, for review): `school_core::render::scene_assets()` and `media::build` now give templates `assets.fonts_css`, `katex_css`, `katex_js` and `gsap_js`, so scenes render offline (HyperFrames otherwise loads GSAP from a CDN). Vendored GSAP 3.15.0 from npm with its licence note in `crates/school-core/assets/gsap/`.

## 2026-12-19 [claude] Video stage prompts (6b)
- Prompts: `pipeline/script/`, `criteria-check/`, `route/` (template picker with slots), `scene-specs/` (custom scene only) and `feedback-triage/`. Each matches the generated schemas and the runner's task wiring from PR #15/#16.
- Route asks kits for `template.json` (`title`, `use`, `engine`, `minSec`, `maxSec`) next to `slots.schema.json`; slot timing refers to line ids, never seconds.
- Agents `scene-planner`, `feedback-triage`, `lesson-scripter` point to the new prompts.
- Hand-off: kits come next (common + math), so real videos still render as stubs until then.

## 2026-12-19 [codex] Phase 6c scene engines (PR #16)
- Added headless Blender rendering with the three-hour timeout, transparent HyperFrames overlays and a per-scene fallback warning for missing science models. Enforced E2 and E3 before rendering and in measured video QA.
- Added an off-by-default Settings switch and MiniMax b-roll client with resumable task polling. Covered the switch, provider lifecycle, engine selection and frame limits in tests.
- Tested Blender 5.3, HyperFrames and FFmpeg on a temporary physics fixture. The 3D scene used 30 of 90 frames. The production science kit is still absent. No paid AI clip was generated.
- Hand-off for Claude — add trusted model builders in `engines/blender/kit/` and matching transparent subject templates per ARCHITECTURE §3.

## 2026-12-19 [codex] Phase 6b template video runner (PR #15)
- Added opt-in `PIPELINE_MODE=video` and generated script, route, custom scene, check and revision schemas. Added kit slot validation, ordered line coverage, a one-custom-scene limit and deterministic HTML building.
- Added ElevenLabs `eleven_v4` narration with word timings, HyperFrames CLI rendering, FFmpeg assembly, captions and posters, ffprobe and silence checks, and contact-sheet review. Connected lesson media and timed feedback to versioned outputs and criteria proposals.
- Tested Arabic maths and English hook excerpts with signed-in Claude, real speech and HyperFrames 0.10.50. Used isolated fixture prompts and title templates plus the voice configs from PR #14. Verified the Arabic v2 slot change preserved the script, narration and timings. Added regression coverage for missing kits and revision selection.
- Hand-off for Claude — production prompts and subject kits are still needed. The stage contracts are in ARCHITECTURE §3. Full-length acceptance remains pending those assets.

## 2026-12-19 [claude] Subject template kits plan and voices
- BUILD_PLAN 6b: videos are built from subject template kits in `engines/hyperframes/kits/<subject>/`. The route stage picks a template and fills its slots, build-scenes becomes deterministic and scene-writer runs only for at most one custom scene per video. About 3 Claude calls per video instead of 3 plus one per scene.
- ARCHITECTURE: kits folder, Blender `kit/`, and updated stage table (route, scene specs, build scenes).
- Voices: `common/sound/voices/ar.json` (Razan, female, MSA) and `en.json` (Professor Helen). VIDEO_CRITERIA F3 and feedback log entry.

## 2026-12-19 [codex] Phase 6a textbook pages (PR #13)
- Added `PIPELINE_MODE=pages`, per-stage limits and `STAGE_TIMEOUT_<STAGE>` overrides. The runner stages textbook text and images, earlier goals and approved material, calls the three writers and the criteria reviewer through Claude Code, validates structured pages, and records diagnostics and corrections.
- Added a shared MiniJinja renderer and `school render-page`. Vendored KaTeX 0.19.1 from the npm `katex` distribution and WOFF2 fonts from `@fontsource/ibm-plex-sans-arabic` 5.3.1 and `@fontsource-variable/inter` 5.3.2 with their licenses in `crates/school-core/assets/`.
- Preserved Arabic direction and section IDs in the dashboard. Added offline rendering, timeout, stage fallback and review cycle tests. Documented operating modes, configuration and the project path issue found with nested Claude runs.
- Hardened the live reviewer integration for absolute project paths, a single fenced JSON report with an introduction and recovery after an interrupted second check. Added regression tests for those cases.
- Tested the Intermediate 1 maths book with the page agents and templates from #12 in isolated storage. Adjusted print pagination after A4 checks found isolated headings and a footer-only sheet. Suppressed repeated chapter and part labels. The video pipeline and feedback routing still use placeholders.
- Hand-off for Claude — the three page kinds now share a preview command, versioned review and section feedback. Keep block IDs stable between revisions.

## 2026-12-18 [claude] Page templates and page prompts (Phase 6a)
- `engines/pages/`: one minijinja template for lesson, practice and chapter review pages, house CSS (blue, RTL/LTR, print, mobile), small JS (KaTeX render, MCQ check, score, saved progress), `labels.json`, and the render contract in README (variables, filters, inlined KaTeX and fonts).
- Samples from the real Intermediate 1 maths book: lesson [1-1-2] Powers and a practice page, both valid against `page.schema.json`; previewed with Chromium at desktop and phone width (about 0.9 MB per page with fonts and KaTeX inlined).
- Prompts: `pipeline/lesson-page-writer/`, `practice-writer/`, `review-writer/`, `page-check/`; agents point to them.
- `common/brand/brand.json`: palette, subject accents, fonts.
- Hand-off for Codex: Phase 6a can render real pages; register the `rich` and `svg` filters as the README says.

## 2026-12-18 [claude] Phase 6 split and stage timeouts
- BUILD_PLAN Phase 6 is now 6a (HTML pages on the real book), 6b (2D video with voice, render, assemble, QA, revisions) and 6c (Blender 3D, AI video).
- Added real stage timeouts (the 60 s stub value would kill every real stage), overridable from `.env.local`.
- Hand-off for Codex: start 6a; Claude delivers the page prompts and `engines/pages/` templates in parallel.

## 2026-12-19 [codex] Phase 5 dashboard (PR #10)
- Built Overview, School, Class, Review inbox, Item review, Video criteria and Settings in `apps/web`. Added generated domain types at the API boundary, SSE refresh, local Inter and IBM Plex Sans Arabic fonts, dark mode, Motion transitions and reduced motion.
- Adapted Button, Dialog and Switch from the [shadcn/ui New York v4 registry](https://ui.shadcn.com/r/styles/new-york-v4/button.json). Added the curriculum tree, book upload, draft editing, coverage checks, nightly timeline, version comparison, feedback pins and proposal decisions.
- Added direct browser routes and transactional edits for unstarted queued items. Documented the API and added a Playwright flow with an isolated planner double to CI. Recorded the distinction between stub timelines and real media in the learnings log.
- Tested the Arabic fixture with the signed-in planner, then verified the full stub cycle without reloading using the local double. Lighthouse accessibility scored 100 on Overview and Class. Screenshots are attached to the PR.
- Hand-off for Claude — the review interface is ready for real scripts, scene start times, captions, thumbnails and self-contained pages with stable section IDs in Phase 6.

## 2026-12-18 [codex] Phase 4 nightly scheduler and resumable stage runner (PR #9)
- Added migration 0004, durable local-night claims, startup and wake catch-up, stable class ordering, priority for revisions and failed retries, and the configurable review backlog guard.
- Replaced manual stub receipts with the shared item runner. Added 17 stage definitions, opt-in two-second stub executors, per-attempt logs and SSE, timeouts, retry, checksum validation, and selective copying from previous versions.
- Publishing sends a new version to review, including warnings after two QA rejections. The last approval completes the class. A server lock prevents competing processes from resuming the same work.
- Added `school setup-launchd`, documented the optional wake command and updated environment and architecture notes. Tested two classes on a live local cron tick, clock-controlled nights, timeout and failure recovery, a killed and restarted server, and a temporary LaunchAgent plist.
- Hand-off for Claude — the stage definitions describe the files and agent names used by stub runs. Real production executors remain in Phase 6.

## 2026-12-18 [codex] Phase 3.1 printed contents and page images (PR #8)
- Added Arabic and English contents parsing before bookmarks and heading heuristics, with continuation pages, wrapped titles, pre-test and test boundaries, and a check for printed page offsets up to three pages.
- Normalized unambiguous Arabic ligatures and brackets, removed isolated diacritics and excluded damaged titles. Added one 150 DPI PNG per PDF page and supplied the planner with text, images and `toc.txt` when present. No OCR.
- Tested the local Intermediate 1 maths PDF in temporary storage. Verified 7 chapters and 40 lessons across pages 7–196, plus 196 images. Added synthetic regression tests, documented storage and local checks, and updated the real-book learning.
- Hand-off for Claude — the planner can verify headings, diagrams and exponents against the staged PNGs.

## 2026-12-18 [claude] Real book test: Phase 3.1 fixes
- Ran Phase 3 extraction (PR #6 branch) on the real Intermediate 1 maths book. Text layer is usable, so no OCR (Tesseract tested and rejected). Headings were noisy; the contents page gives the true structure (7 chapters, 40 lessons).
- BUILD_PLAN: new Phase 3.1 (contents-page parsing, Arabic normalization, page images at ingest) and page images in the Phase 6 context.
- Curriculum prompt: use the contents page and page images, sub-sections as videos, pre-tests as warm-up practice.
- A test plan for the book (134 items: 80 videos, 47 practice, 7 reviews; full coverage) validated against the schemas; kept outside the repo as test output.
- Hand-off for Codex: Phase 3.1 before Phase 4.

## 2026-12-18 [codex] Phase 3 book ingest and curriculum planning (PR #6)
- Extracted per-page UTF-8 text and nested headings with Poppler and lopdf. Added Arabic and English PDF fixtures, heading tests, Poppler setup instructions and CI support for Git LFS and Poppler.
- Connected uploaded books to the curriculum-planner agent. Validated both output files, retried invalid output once, remapped temporary item IDs and saved versioned drafts with coverage before emitting `plan_ready`.
- Added tests for the planner contract, live SSE delivery, failed jobs, restart recovery and rollback. Recorded Arabic text normalization and headless file permissions in `.learnings/`.
- Hand-off for Claude — changes to the planner prompt can be checked against both synthetic books with the optional `live_planner` test in README.

## 2026-12-18 [claude] Curriculum planner prompt
- Added `pipeline/curriculum/prompt.md`: how the book becomes chapters, parts, videos (one idea, 2.5–4 min), practice per part, a chapter review per chapter, and full page coverage with allowed skips.
- Added examples `pipeline/curriculum/examples/physics-prep2-ch1.{plan,coverage}.json`, both validated against the Phase 2 schemas.
- BUILD_PLAN Phase 3: the planner uses temporary ids; the server remaps them to database ids when it saves coverage.
- Hand-off for Codex: Phase 3 can call the real agent.

## 2026-12-18 [codex] Phase 2 review, pages, API and live events (PR #4)
- Added migration 0003 for versions, reviews, pinned notes, proposals, coverage, book ingest jobs and the review backlog setting. Preserved Phase 1 data and regenerated JSON schemas and TypeScript declarations, including structured page blocks.
- Connected the local server to SQLite and storage. Added the school and class routes, PDF uploads and page counts, versioned plans, coverage checks, scheduling dates, item history, review inbox, criteria decisions, settings, media ranges, activity and SSE.
- Manual generation and revisions create labeled stub receipts. Book extraction, the nightly runner and real media generation remain in their planned phases.
- Added upgrade and HTTP integration tests, documented API usage in README and recorded the migration lesson in `.learnings/`.
- Hand-off for Claude: use `pipeline/schemas/page.schema.json` for the page writers and `coverage.schema.json` for each coverage range.

## 2026-12-18 [claude] Review loop and HTML lesson pages (plan update)
- The user asked to review every video before it counts as done, ask for enhancements, and get clean styled HTML attachments so a student can learn the subject end to end with nothing else.
- PROJECT: new flow steps (review, change requests, notes that raise the standard) and the three page types (lesson, practice, chapter review).
- ARCHITECTURE: statuses `in_review` and `changes_requested`, item versions, reviews, §3a pages (Claude writes JSON blocks, `engines/pages/` templates render one self-contained HTML file), §3b review loop with revision priority and a backlog guard, §3c book coverage.
- VIDEO_CRITERIA v2: §G rewritten for pages, new §R for review, H3 changed.
- BUILD_PLAN: new Phase 2a (schema update) before the API; review, coverage and revision endpoints; scheduler, UI and generation phases updated.
- Agents: new lesson-page-writer, review-writer, feedback-triage; practice-writer now writes page JSON; curriculum-planner writes coverage.
- Hand-off for Codex: start Phase 2 with 2a.

## 2026-12-18 [codex] Phase 1 core domain, database and storage (PR #2)
- Added the school, curriculum, job and feedback types in `school-core` and generated 22 JSON schemas and the web TypeScript declarations from them.
- Added embedded SQLite migrations for the school tables, six bilingual grades and nine branches. Included a local migration command and tests for reopening the database and enforcing item constraints.
- Added local storage for bytes and files, output key construction, reserved paths, and the feature-gated S3 stub. Documented setup and the storage boundary in README and `.learnings/`.
- Added domain and storage tests. CI now runs with all features and checks generated files for drift.
- Hand-off for Claude: the curriculum planner can reference `pipeline/schemas/book-structure.schema.json` and `pipeline/schemas/curriculum-plan.schema.json` when preparing the Phase 3 prompt.

## 2026-12-18 [codex] Phase 0 repository and workspace (PR #1)
- Recorded the original files and Git LFS assets as the baseline on GitHub. Added the missing shared ignore rule for `.env` and documented the local settings check in `.learnings/`.
- Added the three-crate Cargo workspace, pnpm workspace, lockfiles and English React placeholder. `./start.sh` builds the UI and starts the local Axum server, which reads `.env.local` and respects `SERVER_PORT`.
- Added CODEOWNERS, the PR template, Rust and web CI checks, and a launcher smoke test. Updated the folder map and README with setup and verification steps.

## 2026-12-17 [claude] English dashboard, GitHub repo recorded
- The user decided the dashboard is English only; Arabic content shows in place with `dir="auto"`. Updated BUILD_PLAN Phase 5, PROJECT, ARCHITECTURE.
- The GitHub repo `awssalrawi/school-classes-studio` exists (empty). BUILD_PLAN Phase 0 now has the exact first-push steps; WORKFLOW records the remote.
- Hand-off for Codex: start Phase 0.

## 2026-12-17 [claude] Project set up
- Created the project from the user's brief: rules (CLAUDE.md = AGENTS.md), PROJECT, ARCHITECTURE, WORKFLOW, VIDEO_CRITERIA v1, BUILD_PLAN, ADR 0001 (stack), `.env.example`, `.gitignore`, `.gitattributes`, `.learnings/`.
- Claude agents written for this project in `.claude/agents/`: curriculum-planner, lesson-scripter, criteria-reviewer, scene-planner, scene-writer, practice-writer, format-checker. scene-planner, scene-writer and format-checker are adapted from `salalem-video-studio/.claude/agents/`; the rest are new.
- Skills copied (not linked) from `~/Desktop/Video-Era/salalem-video-studio/.claude/skills/` on 2026-12-17: animation, blender-director, blender-modeler, camera-cinematography, captions-overlay, character-artist, compositing, cut-the-curve, design-dna, environment-artist, figma, geometry-nodes, gsap-core, gsap-performance, gsap-plugins, gsap-react, gsap-timeline, gsap-utils, hard-surface, huashu-art-motion, hyperframes, hyperframes-cli, hyperframes-registry, lighting, lookdev, materials, media-use, motion-design, motion-doctrine, oversized-cursor, procedural-modeling, prop-artist, qa-review, references, remotion-to-hyperframes, rendering, reverse-any-video, rigging, scene-assembly, seam-craft, set-dressing, slideshow, style-sampling (80 MB).
- Not copied (Salalem-specific or not needed): salalem-tutorial-video, changelog-video, vox-director, model-routing, graphify.
- `.env.local` created with `ELEVENLABS_API_KEY` copied from salalem-video-studio's `.env.local` (not committed).
- Hand-off for Codex: start `docs/BUILD_PLAN.md` Phase 0. Git is not initialised yet; that is Phase 0's first step.
