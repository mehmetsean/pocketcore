# ADR 11: CI settings that save Actions minutes

Status: accepted

## Context
While the repo is private, runs must not use paid minutes. Once the repo is public, runs should stay cheap. A push may only touch docs or replace an earlier push on the same branch.

## Decision
- `concurrency` with `cancel-in-progress` per ref, so a new push cancels the older run.
- `paths-ignore` for `CHANGELOG.md`, `SECURITY.md` and `LICENSE`, on push and pull request. The tests read the README, `THIRD_PARTY_NOTICES.md` and `docs/`, so changes there start a run. `cargo test -p pocketcore-web --test doc_links` checks that no skipped file is one of those or a link target.
- The job runs whether the repository is private or public. Its `runs-on` line in `.github/workflows/ci.yml` picks the runner by visibility.
- One job. The public run uses `ubuntu-latest` with the stable toolchain. No OS or toolchain matrix.
- `timeout-minutes` on every job.
- Public runs cache cargo through a cache action.
- No browser jobs in CI. The wasm build always runs in public runs and is conditional in private runs (see the workflow); the browser check is run locally with `scripts/web_check.mjs`.

## Consequences
A pull request that changes only the skipped files starts no run. If branch protection later requires the check, such a PR needs a fallback job or a ruleset exception.
