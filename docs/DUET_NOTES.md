# Duet notes

One line per judgment call made while working on this repo.

- 2026-12-09: Dependabot PRs #27 and #28 fail `browser_pins` because THIRD_PARTY_NOTICES.md and hard-coded versions in the test are not bumped with them. Opened duet/deps-browser-check, which carries both bumps, the notice lines and a test that reads the versions from the lockfile. If it is merged, Dependabot should close #27 and #28 on its own.
