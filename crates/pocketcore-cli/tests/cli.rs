mod common;
use common::*;
use pocketcore_cli::*;
use proptest::prelude::*;
use std::io::Write;
use std::path::PathBuf;

const BATTERY_CODE: [u8; 21] = [
    0x3E, 0x0A, 0xEA, 0x00, 0x00, 0xFA, 0x00, 0xA0, 0xE0, 0x01, 0x3E, 0x81, 0xE0, 0x02, 0x3E, 0x5A,
    0xEA, 0x00, 0xA0, 0x18, 0xFE,
];

fn go(list: &[&str]) -> (i32, String, String) {
    let mut out = Vec::new();
    let mut err = Vec::new();
    let code = main_with(&args(list), &mut out, &mut err);
    (
        code,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("closed"))
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn p(dir: &std::path::Path, name: &str) -> String {
    dir.join(name).display().to_string()
}

#[test]
fn help_prints_usage_and_exits_zero() {
    let (code, out, err) = go(&["help"]);
    assert_eq!(code, 0);
    assert_eq!(out.trim_end(), USAGE);
    assert_eq!(err, "");
}

#[test]
fn usage_error_exits_two_and_prints_usage() {
    let (code, out, err) = go(&["run"]);
    assert_eq!(code, 2);
    assert_eq!(out, "");
    assert!(err.starts_with("usage error: missing ROM file\n"));
    assert!(err.contains("pocketcore-cli suite <dir>"));
}

#[test]
fn run_prints_the_report_lines() {
    let dir = temp_dir("report");
    std::fs::write(dir.join("a.gb"), plain(&serial_code("ok\n"))).unwrap();
    let (code, out, _) = go(&["run", &p(&dir, "a.gb"), "--frames", "2"]);
    assert_eq!(code, 0);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 4);
    assert_eq!(lines[0], "title: ");
    assert!(lines[1].starts_with("cycles: 35"));
    assert_eq!(
        lines[2],
        format!("framebuffer: fnv1a64 {:016x}", blank_hash())
    );
    assert_eq!(lines[3], "serial: \"ok\\n\"");
}

#[test]
fn run_missing_rom_exits_three() {
    let dir = temp_dir("missing");
    let (code, _, err) = go(&["run", &p(&dir, "none.gb")]);
    assert_eq!(code, 3);
    assert!(err.starts_with("file error: "));
    assert!(err.contains("none.gb"));
}

#[test]
fn run_bad_rom_exits_four() {
    let dir = temp_dir("badrom");
    std::fs::write(dir.join("junk.gb"), b"not a rom").unwrap();
    let (code, _, err) = go(&["run", &p(&dir, "junk.gb")]);
    assert_eq!(code, 4);
    assert_eq!(err, "bad ROM: image has 9 bytes, header needs 336\n");
}

#[test]
fn run_with_save_writes_then_loads() {
    let dir = temp_dir("save");
    std::fs::write(dir.join("g.gb"), rom(0x03, 2, &BATTERY_CODE)).unwrap();
    let rom_path = p(&dir, "g.gb");
    let save_path = p(&dir, "g.sav");
    let (c1, out1, _) = go(&["run", &rom_path, "--frames", "2", "--save", &save_path]);
    assert_eq!(c1, 0);
    assert!(out1.contains("serial: \"\\0\"\n"));
    assert!(out1.ends_with("save: wrote 8192 bytes\n"));
    let bytes = std::fs::read(&save_path).unwrap();
    assert_eq!(bytes.len(), 8192);
    assert_eq!(bytes[0], 0x5A);
    let (c2, out2, _) = go(&["run", &rom_path, "--frames", "2", "--save", &save_path]);
    assert_eq!(c2, 0);
    assert!(out2.contains("serial: \"Z\"\n"));
}

#[test]
fn save_on_a_cartridge_without_battery_is_skipped() {
    let dir = temp_dir("nobat");
    std::fs::write(dir.join("g.gb"), plain(&SPIN)).unwrap();
    let save_path = p(&dir, "g.sav");
    let (code, out, _) = go(&["run", &p(&dir, "g.gb"), "--save", &save_path]);
    assert_eq!(code, 0);
    assert!(out.ends_with("save: skipped, no battery\n"));
    assert!(!PathBuf::from(&save_path).exists());
}

#[test]
fn wrong_size_save_file_exits_five() {
    let dir = temp_dir("badsave");
    std::fs::write(dir.join("g.gb"), rom(0x03, 2, &SPIN)).unwrap();
    std::fs::write(dir.join("g.sav"), [1u8, 2, 3]).unwrap();
    let (code, _, err) = go(&["run", &p(&dir, "g.gb"), "--save", &p(&dir, "g.sav")]);
    assert_eq!(code, 5);
    assert_eq!(err, "bad save: save has 3 bytes, cartridge RAM has 8192\n");
}

#[test]
fn save_path_that_cannot_be_read_or_written_exits_three() {
    let dir = temp_dir("saveio");
    std::fs::write(dir.join("g.gb"), rom(0x03, 2, &SPIN)).unwrap();
    let rom_path = p(&dir, "g.gb");
    let (c1, _, e1) = go(&["run", &rom_path, "--save", &dir.display().to_string()]);
    assert_eq!(c1, 3);
    assert!(e1.starts_with("file error: "));
    let deep = p(&dir, "no/such/folder/g.sav");
    let (c2, _, e2) = go(&["run", &rom_path, "--frames", "1", "--save", &deep]);
    assert_eq!(c2, 3);
    assert!(e2.contains("no/such/folder"));
}

#[test]
fn failing_output_is_reported() {
    let dir = temp_dir("broken");
    std::fs::write(dir.join("g.gb"), plain(&SPIN)).unwrap();
    let cmds = [
        Command::Help,
        Command::Run {
            rom: dir.join("g.gb"),
            frames: 1,
            save: None,
        },
        Command::Suite {
            dir: dir.clone(),
            frames: 1,
            skip_missing: false,
        },
        Command::Suite {
            dir: dir.join("nope"),
            frames: 1,
            skip_missing: true,
        },
    ];
    for cmd in cmds {
        let e = execute(&cmd, &mut Broken).unwrap_err();
        assert_eq!(e.exit_code(), 3, "{cmd:?}");
        assert!(e.to_string().starts_with("file error: output"));
    }
}

#[test]
fn suite_missing_folder_skips_only_with_the_flag() {
    let dir = temp_dir("nofolder");
    let want = p(&dir, "absent");
    let (code, out, err) = go(&["suite", &want, "--skip-missing"]);
    assert_eq!(code, 0);
    assert_eq!(out, format!("skipped: folder not found: {want}\n"));
    assert_eq!(err, "");
    let (code, out, err) = go(&["suite", &want]);
    assert_eq!(code, 3);
    assert_eq!(out, "");
    assert_eq!(err, format!("file error: {want}: folder not found\n"));
}

#[test]
fn frames_zero_and_above_the_cap_exit_two() {
    let (code, _, err) = go(&["run", "x.gb", "--frames", "0"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("usage error: --frames needs a whole number above 0, got '0'\n"));
    let (code, _, err) = go(&["run", "x.gb", "--frames", "1000001"]);
    assert_eq!(code, 2);
    assert!(err.starts_with("usage error: --frames must be at most 1000000, got '1000001'\n"));
    let (code, _, _) = go(&["suite", "x", "--frames", "1000001"]);
    assert_eq!(code, 2);
}

#[test]
fn save_equal_to_the_rom_is_refused() {
    let dir = temp_dir("sameas");
    std::fs::write(dir.join("g.gb"), rom(0x03, 2, &SPIN)).unwrap();
    let before = std::fs::read(dir.join("g.gb")).unwrap();
    let same = p(&dir, "g.gb");
    let dotted = p(&dir, "./g.gb");
    for save in [same.as_str(), dotted.as_str()] {
        let (code, _, err) = go(&["run", &p(&dir, "g.gb"), "--save", save]);
        assert_eq!(code, 2);
        assert!(err.starts_with("usage error: --save must not be the ROM file\n"));
    }
    assert_eq!(std::fs::read(dir.join("g.gb")).unwrap(), before);
}

#[cfg(unix)]
#[test]
fn symlink_saves_are_refused() {
    use std::os::unix::fs::symlink;
    let dir = temp_dir("symsave");
    std::fs::write(dir.join("g.gb"), rom(0x03, 2, &BATTERY_CODE)).unwrap();
    std::fs::write(dir.join("target.sav"), [7u8; 8192]).unwrap();
    symlink(dir.join("target.sav"), dir.join("link.sav")).unwrap();
    symlink(dir.join("g.gb"), dir.join("rom_link.sav")).unwrap();
    symlink(dir.join("nowhere"), dir.join("dangling.sav")).unwrap();
    for name in ["link.sav", "rom_link.sav", "dangling.sav"] {
        let (code, _, err) = go(&["run", &p(&dir, "g.gb"), "--save", &p(&dir, name)]);
        assert_eq!(code, 3, "{name}");
        assert!(err.contains("save path is a symlink"), "{err}");
    }
    assert_eq!(std::fs::read(dir.join("target.sav")).unwrap(), [7u8; 8192]);
    assert!(!dir.join("nowhere").exists());
}

#[test]
fn save_write_leaves_no_temp_file() {
    let dir = temp_dir("atomic");
    std::fs::write(dir.join("g.gb"), rom(0x03, 2, &BATTERY_CODE)).unwrap();
    let (code, _, _) = go(&[
        "run",
        &p(&dir, "g.gb"),
        "--frames",
        "2",
        "--save",
        &p(&dir, "g.sav"),
    ]);
    assert_eq!(code, 0);
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, ["g.gb", "g.sav"]);
}

#[test]
fn oversized_rom_and_save_exit_three() {
    let dir = temp_dir("big");
    let rom_big = std::fs::File::create(dir.join("big.gb")).unwrap();
    rom_big.set_len(MAX_ROM_BYTES + 1).unwrap();
    let (code, _, err) = go(&["run", &p(&dir, "big.gb")]);
    assert_eq!(code, 3);
    assert_eq!(
        err,
        format!(
            "file error: {}: larger than 8388608 bytes\n",
            p(&dir, "big.gb")
        )
    );
    std::fs::write(dir.join("g.gb"), rom(0x03, 2, &SPIN)).unwrap();
    let save_big = std::fs::File::create(dir.join("big.sav")).unwrap();
    save_big.set_len(MAX_SAVE_BYTES + 1).unwrap();
    let (code, _, err) = go(&["run", &p(&dir, "g.gb"), "--save", &p(&dir, "big.sav")]);
    assert_eq!(code, 3);
    assert!(err.ends_with("larger than 131072 bytes\n"), "{err}");
    let (code, out, _) = go(&["suite", &dir.display().to_string(), "--frames", "1"]);
    assert_eq!(code, 0);
    assert!(out.contains("| big.gb | error | file error: "));
    assert!(out.contains("larger than 8388608 bytes |"));
}

#[test]
fn files_at_the_cap_are_read() {
    let dir = temp_dir("atcap");
    let mut image = rom(0x03, 2, &SPIN);
    image.resize(MAX_ROM_BYTES as usize, 0);
    std::fs::write(dir.join("max.gb"), image).unwrap();
    let (code, _, err) = go(&["run", &p(&dir, "max.gb"), "--frames", "1"]);
    assert_ne!(code, 3, "{err}");
}

#[cfg(unix)]
#[test]
fn suite_skips_symlinks_and_non_regular_entries() {
    use std::os::unix::fs::symlink;
    let dir = temp_dir("skiplinks");
    let other = temp_dir("skipother");
    std::fs::write(other.join("real.gb"), plain(&serial_code("Passed"))).unwrap();
    symlink(other.join("real.gb"), dir.join("link.gb")).unwrap();
    symlink(&other, dir.join("dirlink.gb")).unwrap();
    symlink(other.join("none.gb"), dir.join("dangling.gb")).unwrap();
    std::fs::create_dir(dir.join("x.gb")).unwrap();
    std::fs::write(dir.join("x.gb/inner.gb"), plain(&serial_code("Passed"))).unwrap();
    std::fs::write(dir.join("ok.gb"), plain(&serial_code("Passed"))).unwrap();
    let (code, out, _) = go(&["suite", &dir.display().to_string(), "--frames", "2"]);
    assert_eq!(code, 0);
    let rows: Vec<&str> = out.lines().filter(|l| l.contains(".gb")).collect();
    assert_eq!(rows, ["| ok.gb | pass | serial Passed |"]);
    assert!(out.ends_with("Passed 1 of 1.\n"));
}

#[test]
fn suite_reads_uppercase_extension_and_skips_a_folder_named_gb() {
    let dir = temp_dir("upper");
    std::fs::write(dir.join("UP.GB"), plain(&serial_code("Passed"))).unwrap();
    std::fs::create_dir(dir.join("x.gb")).unwrap();
    let (code, out, _) = go(&["suite", &dir.display().to_string(), "--frames", "2"]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "| ROM | Result | Detail |\n| --- | --- | --- |\n| UP.GB | pass | serial Passed |\n\nPassed 1 of 1.\n"
    );
}

#[test]
fn suite_runs_an_mbc3_rom() {
    let dir = temp_dir("mbc3");
    std::fs::write(
        dir.join("clock.gb"),
        rom(0x10, 2, &serial_code("Passed")[..]),
    )
    .unwrap();
    let (code, out, _) = go(&["suite", &dir.display().to_string(), "--frames", "2"]);
    assert_eq!(code, 0);
    assert!(
        out.contains("| clock.gb | pass | serial Passed |\n"),
        "{out}"
    );
}

#[test]
fn suite_table_has_one_row_per_rom_in_name_order() {
    let dir = temp_dir("table");
    let w = |name: &str, bytes: Vec<u8>| std::fs::write(dir.join(name), bytes).unwrap();
    w("a_bad.gb", b"junk".to_vec());
    w("b_blargg_fail.gb", plain(&serial_code("Failed")));
    w("c_loop.gb", plain(&SPIN));
    w(
        "d_moon_fail.gb",
        plain(&signature_code(0x42, 0x42, 0x42, 0x42, 0x42, 0x42)),
    );
    w(
        "e_moon_pass.gb",
        plain(&signature_code(3, 5, 8, 13, 21, 34)),
    );
    w("f_blargg_pass.GB", plain(&serial_code("Passed")));
    w("notes.txt", b"ignore me".to_vec());
    std::fs::create_dir(dir.join("folder.gb")).unwrap();
    let (code, out, _) = go(&["suite", &dir.display().to_string(), "--frames", "2"]);
    assert_eq!(code, 0);
    let want = "\
| ROM | Result | Detail |
| --- | --- | --- |
| a_bad.gb | error | bad ROM: image has 4 bytes, header needs 336 |
| b_blargg_fail.gb | fail | serial Failed |
| c_loop.gb | timeout | no verdict in 2 frames |
| d_moon_fail.gb | fail | register signature 0x42 |
| e_moon_pass.gb | pass | register signature 3 5 8 13 21 34 |
| f_blargg_pass.GB | pass | serial Passed |

Passed 2 of 6.
";
    assert_eq!(out, want);
}

#[test]
fn suite_with_no_roms_prints_an_empty_table() {
    let dir = temp_dir("empty");
    let (code, out, _) = go(&["suite", &dir.display().to_string()]);
    assert_eq!(code, 0);
    assert_eq!(
        out,
        "| ROM | Result | Detail |\n| --- | --- | --- |\n\nPassed 0 of 0.\n"
    );
}

#[test]
fn pipes_in_names_do_not_break_the_table() {
    let dir = temp_dir("pipe");
    std::fs::write(dir.join("a|b.gb"), plain(&serial_code("Passed"))).unwrap();
    let (_, out, _) = go(&["suite", &dir.display().to_string()]);
    assert!(out.contains("| a b.gb | pass | serial Passed |\n"));
}

#[cfg(unix)]
#[test]
fn unreadable_entries_are_reported() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("perm");
    let file = dir.join("locked.gb");
    std::fs::write(&file, plain(&SPIN)).unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).unwrap();
    let readable = std::fs::read(&file).is_ok();
    let (code, out, _) = go(&["suite", &dir.display().to_string()]);
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(code, 0);
    if !readable {
        assert!(out.contains("| locked.gb | error | "));
    }
    let closed = temp_dir("permdir");
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o000)).unwrap();
    let listable = std::fs::read_dir(&closed).is_ok();
    let (code, _, err) = go(&["suite", &closed.display().to_string()]);
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o755)).unwrap();
    if !listable {
        assert_eq!(code, 3);
        assert!(err.starts_with("file error: "));
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn random_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..0x9000)) {
        let _ = run_rom(&bytes, 1, None);
    }

    #[test]
    fn random_code_behind_a_valid_header_never_panics(
        body in proptest::collection::vec(any::<u8>(), 0..0x2000),
        kind in prop_oneof![Just(0x00u8), Just(0x01u8), Just(0x03u8), Just(0x13u8), Just(0x1Bu8)],
        save in proptest::collection::vec(any::<u8>(), 0..0x2100),
    ) {
        let image = rom(kind, 2, &body);
        let r = run_rom(&image, 1, Some(&save));
        if let Err(e) = r {
            prop_assert!(matches!(e, CliError::Save(_)));
        }
    }

    #[test]
    fn same_rom_and_frames_give_the_same_hash_and_enough_cycles(
        body in proptest::collection::vec(any::<u8>(), 0..0x400),
        frames in 1u64..4,
    ) {
        let image = rom(0x00, 0, &body);
        let a = run_rom(&image, frames, None).unwrap();
        let b = run_rom(&image, frames, None).unwrap();
        prop_assert_eq!(a.hash, b.hash);
        prop_assert_eq!(a.cycles, b.cycles);
        prop_assert!(a.cycles >= frames * FRAME_CYCLES);
    }

    #[test]
    fn random_arguments_never_panic(list in proptest::collection::vec("[ -~]{0,8}", 0..6)) {
        let _ = parse_args(&list);
    }
}
