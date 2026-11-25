# ADR 11: CI settings that save Actions minutes

Status: accepted

## Context
Actions stays off while the repo is private, so the job also has a public-repo condition. Once the repo is public, standard runners do not use paid minutes, but runs should stay cheap. Most pushes only touch docs or repeat an earlier push on the same branch.

## Decision
- `concurrency` with `cancel-in-progress` per ref, so a new push cancels the older run.
- `paths-ignore` for Markdown, `docs/` and LICENSE, on push and pull request.
- The job runs only when the repository is public (`if: github.event.repository.private == false`).
- One job on `ubuntu-latest` with the stable toolchain only. No OS or toolchain matrix.
- `timeout-minutes` on every job.
- Cargo cache through a cache action.
- No browser jobs in CI. The wasm build runs only when the repository is public (ADR 19); the browser check is run locally with `scripts/web_check.mjs`.

## Consequences
Docs-only pull requests start no run. If branch protection later requires the check, a docs-only PR needs a fallback job or a ruleset exception. This ADR is numbered 11 because ADRs 4 to 10 are reserved in `docs/spec.md`.
