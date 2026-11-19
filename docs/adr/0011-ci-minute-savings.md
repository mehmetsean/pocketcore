# ADR 11: CI settings that save Actions minutes

Status: accepted

## Context
Actions minutes are limited. Most pushes only touch docs or repeat an earlier push on the same branch.

## Decision
- `concurrency` with `cancel-in-progress` per ref, so a new push cancels the older run.
- `paths-ignore` for Markdown, `docs/` and LICENSE, on push and pull request.
- One job on `ubuntu-latest` with the stable toolchain only. No OS or toolchain matrix.
- `timeout-minutes` on every job.
- Cargo cache through a cache action.
- No browser jobs until the web demo exists (PR 13).

## Consequences
Docs-only pull requests start no run. If branch protection later requires the check, a docs-only PR needs a fallback job or a ruleset exception. This ADR is numbered 11 because ADRs 4 to 10 are reserved in `docs/spec.md`.
