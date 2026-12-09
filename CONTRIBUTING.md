# Contributing

This is a personal portfolio project. Outside code contributions are not accepted, but issues are welcome: bug reports, wrong numbers in the docs, or a crash on some input. For a security problem, see SECURITY.md.

## Run the checks

```
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
bash scripts/selftest_suite.sh
```

The full list, including the wasm build and the browser check, is under "Check it" in README.md. No ROM file may be added to the repo.

## Branches and pull requests

- Work on a branch, never on `main`.
- Open a pull request into `main`. CI runs fmt, clippy, the tests, the bench build, the self-test script and the wasm build.
- Merge only when CI is green. Keep each pull request to one change.
