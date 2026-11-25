# ADR 11: CI settings that save Actions minutes

Status: accepted

## Context
While the repo is private, runs must not use paid minutes. Once the repo is public, standard runners do not use paid minutes, but runs should stay cheap. Most pushes only touch docs or repeat an earlier push on the same branch.

## Decision
- `concurrency` with `cancel-in-progress` per ref, so a new push cancels the older run.
- `paths-ignore` for Markdown, `docs/` and LICENSE, on push and pull request.
- The job runs whether the repository is private or public. Its `runs-on` line in `.github/workflows/ci.yml` picks the runner by visibility.
- One job. The public run uses `ubuntu-latest` with the stable toolchain. No OS or toolchain matrix.
- `timeout-minutes` on every job.
- Public runs cache cargo through a cache action.
- No browser jobs in CI. The wasm build always runs in public runs and is conditional in private runs (see the workflow); the browser check is run locally with `scripts/web_check.mjs`.

## Consequences
Docs-only pull requests start no run. If branch protection later requires the check, a docs-only PR needs a fallback job or a ruleset exception. This ADR is numbered 11 because ADRs 4 to 10 are reserved in `docs/spec.md`.
