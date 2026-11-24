# Test ROM results

Status: no test ROMs have been run, so the table is empty. ROMs are not in this repo and are not downloaded.

Run it on a folder of ROMs you own or that are freely licensed:

```
scripts/run_suites.sh /path/to/your/test-roms
scripts/run_suites.sh /path/to/your/test-roms 8000
```

The second number is the frame cap per ROM (default 4000). The script prints the table below for every `.gb` file in the folder, sorted by name, and skips with exit code 0 when the folder is missing.

Result values:
- pass: serial text ends in `Passed`, or B, C, D, E, H, L equal 3, 5, 8, 13, 21, 34 after `LD B,B`.
- fail: serial text ends in `Failed`, or all six registers equal 0x42 after `LD B,B`.
- timeout: no verdict inside the frame cap.
- error: the file was rejected, for example an unsupported cartridge type.

| ROM | Result | Detail |
| --- | --- | --- |

Passed 0 of 0.

Limits: no boot ROM, the registers are set to the documented post-boot values (ADR 3). Serial is read by the runner, not by the core (ADR 14). The acid2 ROMs are not supported by the runner.
