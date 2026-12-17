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

## 2026-12-18 Check both local environment filenames before staging
- Category / Area / Status: best_practice / infra / resolved
- What happened: The original ignore rules covered `.env.local` but missed `.env`. The baseline excluded both, and Phase 0 added the missing shared rule.
- What to do next time: Run `git check-ignore -v .env .env.local data/example` and inspect the staged paths before committing. Keep only the empty-key template `.env.example` in Git.
