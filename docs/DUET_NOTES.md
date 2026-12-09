# Duet notes

One dated line per judgment call made while working on this repo.

- 2026-12-09: Dependabot PRs #27 and #28 fail `browser_pins` because THIRD_PARTY_NOTICES.md and hard-coded versions in the test are not bumped with them. Opened #30 (duet/deps-browser-check) with both bumps, the notice lines and a test that reads the versions from the lockfile. If it is merged, Dependabot should close #27 and #28 on its own.
- 2026-12-09: SECURITY.md asked for public issues; changed it to private security advisories and "latest main only", the same wording as the other repos.
- 2026-12-09: Added a CI badge under the README title. No test reads the first lines of the README; doc_links skips http links.
- 2026-12-09: docs/SUMMARY.md does not link to SECURITY.md, CHANGELOG.md or LICENSE, because `ci_skips_only_files_no_test_reads` fails if a doc links a file that CI ignores.
- 2026-12-09: Every command in the README was checked against the scripts and Cargo files and matched, so no readme-fix branch was opened. Cargo commands were not run here (they would fetch crates); CI runs them.
- 2026-12-09: Coverage could not be measured here. The llvm-profdata on this machine (LLVM 18) cannot read profiles from rustc 1.97, and llvm-tools was not installed. The new tests in crates/pocketcore-core/tests/duet_extra.rs go to the parts with no direct test of their own: the register pair and flag helpers in regs.rs, RamBus in bus.rs and the text of every CartError.
- 2026-12-09: No speed change. In a local release build the full system run spends its time across the PPU dot loop (about 29 percent of instructions under callgrind), the APU (14), line drawing (12), the CPU (11) and bus reads (9), so no one spot dominates. A tried early return in the PPU STAT line check ran slower, so it was dropped.
