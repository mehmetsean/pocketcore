# Third party notices

## Dependencies
Dev only: proptest and its own dependencies (test builds, never shipped). proptest is MIT OR Apache-2.0. The full list with licenses is in Cargo.lock; each crate keeps its own license.
Fuzz target only (`fuzz/`, outside the default workspace, never shipped), 10 crates from `fuzz/Cargo.lock`:
- libfuzzer-sys 0.4.13: (MIT OR Apache-2.0) AND NCSA. It bundles LLVM libFuzzer, which is Apache-2.0 with LLVM exception. Check: read the LICENSE files in the libfuzzer-sys source under ~/.cargo/registry/src/.
- arbitrary 1.5.0, cc 1.11.3, cfg-if 1.0.5, find-msvc-tools 0.1.15, getrandom 0.4.3, jobserver 0.1.35, libc 0.2.191 and shlex 2.0.1: MIT OR Apache-2.0.
- r-efi 6.0.0: MIT OR Apache-2.0 OR LGPL-2.1-or-later. The MIT option is the one taken.
Check: `cd fuzz && cargo metadata --format-version 1`, then read the `license` field of each package.

## Browser check
Dev only: used by `scripts/web_check.mjs`, not part of the web page and not stored in this repo. The 4 npm packages in `scripts/browser/package-lock.json`:
- @axe-core/playwright 4.14.1: MPL-2.0
- axe-core 4.14.1: MPL-2.0
- playwright 1.65.2: Apache-2.0
- playwright-core 1.65.2: Apache-2.0

Check: `cargo test -p pocketcore-web --test browser_pins` compares this list with the lockfile. The browser that `playwright install` downloads is not in this repo and keeps its own licenses.

## Documentation used as reference
- Pan Docs (public hardware documentation, https://github.com/gbdev/pandocs). License: CC0-1.0 (check: `gh api repos/gbdev/pandocs/license --jq .license.spdx_id`). No code is copied from it.

## Test ROMs
No test ROM is included in this repo. Suites such as Blargg, Mooneye and the acid2 ROMs are external and user-supplied. Their licenses are recorded here when verified.

## Trademarks
Not affiliated with or endorsed by Nintendo. Trademarks belong to their owners.
