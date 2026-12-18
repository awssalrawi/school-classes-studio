# Errors

Failures in builds, renders and nightly runs, with the fix. Newest first.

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

## 2026-12-18 Headless curriculum planner returned no files
- Category / Area / Status: knowledge_gap / backend / resolved
- What happened: The CLI exited successfully with Write permissions alone but neither output file appeared. The planner succeeded with Edit and Write rules scoped to the two output paths.
- What to do next time: Verify actual file creation with a live fixture and validate both files independently of the CLI exit code. Keep the allowed paths specific to each job.
