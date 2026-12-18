# Workflow: Claude and Codex

## Ownership
| Area | Owner | The other agent may |
|---|---|---|
| `crates/`, `apps/web/`, `pipeline/*/stage.toml`, `pipeline/schemas/` | Codex | open PRs for text and content |
| `pipeline/*/prompt.md`, `.claude/agents/` | Claude | review |
| `docs/VIDEO_CRITERIA.md`, `common/styles/`, `common/brand/` | Claude | propose changes in a PR |
| `engines/hyperframes/`, `engines/blender/`, `engines/pages/` (look, scenes, templates) | Claude | add runners and CLI wrappers |
| `engines/aivideo/` | Codex (API client), Claude (prompts) | — |
| `.claude/skills/` | Claude | — |
| `.agents/skills/`, `.github/`, CI | Codex | — |
| `docs/` (other files) | shared | each updates the docs for what it changed |

## Branches and PRs
- Remote: https://github.com/awssalrawi/school-classes-studio (owner @awssalrawi).
- Every change is a branch: `claude/<topic>` or `codex/<topic>`. `main` is protected; the user (@awssalrawi) reviews and merges.
- One topic per PR. The description says what changed, why, and how it was checked.
- Update `CHANGELOG.md` in the same PR.

## Hand-off
When one agent finishes something the other needs, add a "Hand-off" line in the CHANGELOG entry: who it is for and what they can do now.

## Order of work
Codex follows `docs/BUILD_PLAN.md` phase by phase and checks each phase's acceptance list before the next. Claude writes the stage prompts and criteria the phases need (listed in the same plan under "Claude").
