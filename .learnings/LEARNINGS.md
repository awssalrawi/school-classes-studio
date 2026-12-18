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
