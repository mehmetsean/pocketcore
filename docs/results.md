# Test ROM results

Status: no public test ROM has been run. The only run is the runner's own self-test on five tiny ROMs written for this repo (see below). ROMs from outside are not in this repo and are not downloaded.

Run it on a folder of ROMs you own or that are freely licensed:

```
scripts/run_suites.sh /path/to/your/test-roms
scripts/run_suites.sh /path/to/your/test-roms 8000
```

The second number is the frame cap per ROM (default 4000). The script prints the table below for every `.gb` file in the folder, sorted by name, and returns exit code 3 when the folder is missing. Add `--skip-missing` (`scripts/run_suites.sh --skip-missing <folder>`) to skip with exit code 0 instead. There is no total time cap: every ROM runs up to the frame cap. Files over 8 MiB, symlinks and folders are not run.

Result values:
- pass: serial text ends in `Passed`, or B, C, D, E, H, L equal 3, 5, 8, 13, 21, 34 after `LD B,B`.
- fail: serial text ends in `Failed`, or all six registers equal 0x42 after `LD B,B`.
- timeout: no verdict inside the frame cap.
- error: the file was rejected, for example an unsupported cartridge type.

Self-test run (`scripts/selftest_suite.sh`, frame cap 300; it runs in the local check and in CI on pull requests and pushes to main, except changes that touch only `CHANGELOG.md`, `SECURITY.md` or `LICENSE`). The ROMs are made by `scripts/make_selftest_roms.py`: two serial text ROMs, two register signature ROMs and one ROM that spins forever. The script reads this table from this file, compares it with the real output and exits 1 on any difference. It also checks that a table with one changed row differs from the real output and that the ROM maker refuses a non-empty folder, a file and a link. This shows the runner reads the four verdicts correctly. It says nothing about CPU, PPU or APU accuracy.

| ROM | Result | Detail |
| --- | --- | --- |
| a_serial_pass.gb | pass | serial Passed |
| b_serial_fail.gb | fail | serial Failed |
| c_regs_pass.gb | pass | register signature 3 5 8 13 21 34 |
| d_regs_fail.gb | fail | register signature 0x42 |
| e_spin_timeout.gb | timeout | no verdict in 300 frames |

Passed 2 of 5.

Public suites (Blargg, Mooneye, acid2): not run. When you run one, the table has the same columns and the result is yours to record.

ROM integrity is not pinned yet: `scripts/suites.sha256` has no hashes, so a result cannot be tied to an exact ROM file.

CGB mode: no CGB test ROM has been run. The only CGB picture check is `cgb_sprite_scene_hash_matches_a_hand_built_picture` in `crates/pocketcore-cli/tests/run.rs`, run with `cargo test -p pocketcore-cli --test run`.

Limits: no boot ROM, the registers are set to the documented post-boot values (ADR 3). Serial is read by the runner, not by the core (ADR 14). The acid2 ROMs are not supported by the runner.
