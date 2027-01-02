# Learnings

Corrections, insights and knowledge gaps found while building and running the studio. Newest first.

**Categories:** correction | knowledge_gap | best_practice
**Areas:** video | curriculum | backend | frontend | infra | docs
**Statuses:** pending | resolved | promoted (to a rule, prompt or VIDEO_CRITERIA) | wont_fix

Entry format:
```markdown
## YYYY-MM-DD <short title>
- Category / Area / Status:
- What happened:
- What to do next time:
- Promoted to: (file and rule id, when promoted)
```

## 2027-01-02 A miscount cut good teaching
- Category / Area / Status: correction / video / promoted
- What happened: The checker said 309 words, the script had 281. The automatic fix then removed three reasons, and the next checks passed because they only looked at the new script.
- What to do next time: Count in code, never in a prompt. Compare every remake with the last version, line by line, before handing it over.
- Promoted to: VIDEO_CRITERIA R5, M8; `script_facts` in the runner

## 2027-01-02 Warnings listed that nobody could fix
- Category / Area / Status: correction / video / promoted
- What happened: QA sent faults back once, to a stage that could not fix them (words built into a template, a next lesson title nobody was given), and reported things it could not see. Awss got the list.
- What to do next time: When a warning repeats, ask which stage can fix it and whether that stage has the input. Fix templates and inputs, not the text of the warning.
- Promoted to: runner correction rounds, pipeline/qa/prompt.md

## 2027-01-02 Invented part labels clash with the book
- Category / Area / Status: correction / docs / promoted
- What happened: The practice page grouped book exercises 2 to 6 as (أ) to (هـ), so students could not match them to the book.
- What to do next time: Look at the page image for how the book marks exercises and reuse its number or letter.
- Promoted to: VIDEO_CRITERIA G7, page prompts

## 2026-12-20 GSAP seek skips callbacks
- Category / Area / Status: knowledge_gap / video / resolved
- What happened: A chalk stick driven by the timeline's `onUpdate` never moved in renders, because the renderer seeks with events suppressed.
- What to do next time: Drive per-frame JS from a function property tweened on the timeline (`{clock(v){…}}`), which runs on every seek. In Playwright, wrap `seek()` in braces so the timeline object is not returned.
- Promoted to: engines/hyperframes/README.md (Chalkboard theme)

## 2026-12-20 First real maths video was too fast and too abstract
- Category / Area / Status: correction / video / promoted
- What happened: Awss found the speech too fast, an example mentioned before it was introduced, "حل" read as "hul", and equations without shapes. Scenes and the thumbnail also started empty.
- What to do next time: Teach less and slowly, introduce each example with pictures, write full tashkeel on words with two readings, and look at the first frame of every scene.
- Promoted to: VIDEO_CRITERIA M1–M8, script, criteria-check and route prompts

## 2026-12-21 The voice changes from take to take
- Category / Area / Status: insight / voice / promoted
- What happened: "جِدْ قيمةَ" came out right in one take and as "jiddu" in another. One good sample proved nothing.
- What to do next time: Make 5 takes of a suspect word and look at the spectrogram for the extra vowel before choosing a spelling.
- Promoted to: `common/sound/pronunciation/ar.json`

## 2026-12-21 Check the chalk mid-stroke, not only the finished board
- Category / Area / Status: insight / video / open
- What happened: Contact sheets showed finished lines, so an equation being written right to left was missed until frames 1 s into each scene were checked.
- What to do next time: Look at a frame about 1 s after each scene and each step starts.

## 2026-12-21 Spread timing shows the wrong picture
- Category / Area / Status: correction / video / promoted
- What happened: Two groups revealed in one line were spread over it, so the females card appeared while the voice said "25 males".
- What to do next time: Time each reveal from the aligned words, not by fractions of a line.
- Promoted to: VIDEO_CRITERIA M11, route prompt, `_base/base.js`

## 2026-12-21 Tashkeel does not fix every word
- Category / Area / Status: knowledge_gap / video / promoted
- What happened: مُزارِعٌ with full vowels was still read "mezari".
- What to do next time: Put the word in the pronunciation list with a spelling a reviewer has heard to work.
- Promoted to: VIDEO_CRITERIA M4, `common/sound/pronunciation/ar.json`

## 2026-12-20 The word range depends on the voice
- Category / Area / Status: knowledge_gap / video / promoted
- What happened: The same script took 3:58 with Asmaa and 4:35 with The Arabic Coach, at the same tempo.
- What to do next time: After a voice change, time one full script and reset the word range before making more videos.
- Promoted to: VIDEO_CRITERIA M1, script and criteria-check prompts

## 2026-12-20 ElevenLabs v4 ignores the speed setting
- Category / Area / Status: knowledge_gap / video / resolved
- What happened: The same line at speed 0.7, 0.8 and 1.0 came back with almost the same length.
- What to do next time: Set `tempo` in the voice file, which slows the audio with FFmpeg and stretches the word timings.

## 2026-12-20 A sleeping Mac pauses the run
- Category / Area / Status: knowledge_gap / infra / resolved
- What happened: The Mac slept during a render and the pipeline stopped until it woke.
- What to do next time: Run `caffeinate -i -w <server pid>` while a video is being made.

## 2026-12-19 Count rendered frames for scene limits
- Category / Area / Status: best_practice / video / resolved
- What happened: Narration seconds and rendered frame boundaries can differ. The audio track can also outlast the picture.
- What to do next time: Round cumulative boundaries for planning, then compare actual scene frames against the final video stream at the same frame rate.

## 2026-12-19 Separate media probe output from the reviewer response
- Category / Area / Status: correction / video / resolved
- What happened: QA logged both ffprobe and Claude output. Parsing the entire log as one JSON object failed on live renders.
- What to do next time: Preserve all diagnostics and parse only the current command’s response.

## 2026-12-19 Resolve agent input paths from the actual project root
- Category / Area / Status: correction / backend / resolved
- What happened: In a nested test site the reviewer resolved relative paths from the enclosing Git checkout. The noninteractive read rules denied those paths.
- What to do next time: Give the agent the exact working directory and staged input paths. Verify a real read with the same permissions before a full run.

## 2026-12-19 Test review timing independently of generated media
- Category / Area / Status: best_practice / frontend / resolved
- What happened: Stub MP4, JPEG and VTT files contain text. A native player cannot supply a playback position from them.
- What to do next time: Use the explicit stub warning to show a labeled time selector. Verify that timed and section notes survive a revision through the versions API. Exercise native playback separately once real media is available.

## 2026-12-18 Recover the same version after a nightly interruption
- Category / Area / Status: best_practice / backend / resolved
- What happened: A server can stop after a stage writes files and before publication. The local date alone cannot distinguish an interrupted run from a finished one.
- What to do next time: Persist the slot date, active item and version directory together. Check the completed job and its input and output hashes before reusing files. Test by killing a real server during a stage and restarting on the same SQLite database.

## 2026-12-18 Real school PDFs: text layer yes, OCR no, images needed
- Category / Area / Status: knowledge_gap / curriculum / resolved
- What happened: The Iraqi Intermediate 1 maths book has a text layer but no outline. Poppler text reverses lam-alef, mirrors brackets, scatters diacritics and loses superscripts; heading heuristics found 419 noisy headings. Tesseract ara+eng was worse on maths. The contents page parsed cleanly into 7 chapters and 40 lessons.
- What to do next time: parse the contents page first, normalize Arabic, and give content agents the page images.
- The second contents page has no repeated label, and a lesson spans two lines. Follow consecutive dotted entries and join wrapped titles before computing ranges. Keep ambiguous plain lam-alef sequences for visual review.
- Promoted to: BUILD_PLAN Phase 3.1, pipeline/curriculum/prompt.md

## 2026-12-18 Preserve Arabic reading order in PDF text
- Category / Area / Status: best_practice / curriculum / resolved
- What happened: Poppler returned Arabic presentation forms and direction controls around a numbered heading. Removing just the controls joined the section number to the title.
- What to do next time: Use layout text for reading order and bounding boxes for size. Test mixed direction headings and normalize only Arabic presentation forms so mathematical superscripts survive.

## 2026-12-18 Exercise SQLite upgrades with existing child rows
- Category / Area / Status: best_practice / backend / resolved
- What happened: Expanding the item status constraint required rebuilding the table. SQLite retargets dependent foreign keys on rename, so dropping the old parent too early could discard jobs and feedback.
- What to do next time: Copy dependent rows before dropping the old tables. Test a populated upgrade, foreign key checks and cascading deletion in addition to fresh installs.

## 2026-12-18 Reserve database and scratch paths in local storage
- Category / Area / Status: best_practice / backend / resolved
- What happened: The default storage root also contains SQLite files and the scratch directory. A recursive listing of every file would expose both as media objects.
- What to do next time: Keep storage key validation consistent across reads, writes, URLs, deletion and listing. Test private paths and symlinks alongside ordinary files.

## 2026-12-18 Check both local environment filenames before staging
- Category / Area / Status: best_practice / infra / resolved
- What happened: The original ignore rules covered `.env.local` but missed `.env`. The baseline excluded both, and Phase 0 added the missing shared rule.
- What to do next time: Run `git check-ignore -v .env .env.local data/example` and inspect the staged paths before committing. Keep only the empty-key template `.env.example` in Git.
