use crate::error::CliError;
use std::path::PathBuf;

/// Run default.
pub const DEFAULT_RUN_FRAMES: u64 = 60;
/// Suite default.
pub const DEFAULT_SUITE_FRAMES: u64 = 4000;

/// Frame cap.
pub const MAX_FRAMES: u64 = 1_000_000;

/// Parsed command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    /// One ROM.
    Run {
        /// ROM.
        rom: PathBuf,
        /// Frames to run.
        frames: u64,
        /// Save file.
        save: Option<PathBuf>,
    },
    /// Folder.
    Suite {
        /// Folder.
        dir: PathBuf,
        /// Frame cap.
        frames: u64,
        /// Skip flag.
        skip_missing: bool,
    },
    /// Print usage.
    Help,
}

/// Usage text.
pub const USAGE: &str = "usage:
  pocketcore-cli run <rom> [--frames N] [--save <file>]
  pocketcore-cli suite <dir> [--frames N] [--skip-missing]
  pocketcore-cli help
exit codes: 0 ok, 2 usage, 3 file, 4 bad ROM, 5 bad save";

fn number(flag: &str, text: &str) -> Result<u64, CliError> {
    match text.parse::<u64>() {
        Ok(n) if n > 0 && n <= MAX_FRAMES => Ok(n),
        Ok(n) if n > MAX_FRAMES => Err(CliError::Usage(format!(
            "{flag} must be at most {MAX_FRAMES}, got '{text}'"
        ))),
        _ => Err(CliError::Usage(format!(
            "{flag} needs a whole number above 0, got '{text}'"
        ))),
    }
}

/// Parse arguments.
pub fn parse_args(args: &[String]) -> Result<Command, CliError> {
    let Some(name) = args.first() else {
        return Err(CliError::Usage("missing command".to_string()));
    };
    let mut positional: Option<PathBuf> = None;
    let mut frames: Option<u64> = None;
    let mut save: Option<PathBuf> = None;
    let mut skip_missing = false;
    let is_run = match name.as_str() {
        "run" => true,
        "suite" => false,
        "help" | "--help" | "-h" => return Ok(Command::Help),
        other => return Err(CliError::Usage(format!("unknown command '{other}'"))),
    };
    let mut rest = args[1..].iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--frames" => {
                let v = rest
                    .next()
                    .ok_or_else(|| CliError::Usage("--frames needs a value".to_string()))?;
                if frames.is_some() {
                    return Err(CliError::Usage("--frames given twice".to_string()));
                }
                frames = Some(number("--frames", v)?);
            }
            "--save" if is_run => {
                let v = rest
                    .next()
                    .ok_or_else(|| CliError::Usage("--save needs a file".to_string()))?;
                save = Some(PathBuf::from(v));
            }
            "--skip-missing" if !is_run => skip_missing = true,
            flag if flag.starts_with("--") => {
                return Err(CliError::Usage(format!("unknown option '{flag}'")));
            }
            path => {
                if positional.is_some() {
                    return Err(CliError::Usage(format!("extra argument '{path}'")));
                }
                positional = Some(PathBuf::from(path));
            }
        }
    }
    let Some(path) = positional else {
        let what = if is_run { "ROM file" } else { "folder" };
        return Err(CliError::Usage(format!("missing {what}")));
    };
    if is_run {
        Ok(Command::Run {
            rom: path,
            frames: frames.unwrap_or(DEFAULT_RUN_FRAMES),
            save,
        })
    } else {
        Ok(Command::Suite {
            dir: path,
            frames: frames.unwrap_or(DEFAULT_SUITE_FRAMES),
            skip_missing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    fn usage_text(r: Result<Command, CliError>) -> String {
        match r {
            Err(CliError::Usage(m)) => m,
            other => panic!("expected usage error, got {other:?}"),
        }
    }

    #[test]
    fn run_with_defaults() {
        assert_eq!(
            parse_args(&a(&["run", "g.gb"])),
            Ok(Command::Run {
                rom: PathBuf::from("g.gb"),
                frames: 60,
                save: None
            })
        );
    }

    #[test]
    fn run_with_all_options_in_any_order() {
        let want = Ok(Command::Run {
            rom: PathBuf::from("g.gb"),
            frames: 5,
            save: Some(PathBuf::from("s.sav")),
        });
        assert_eq!(
            parse_args(&a(&["run", "g.gb", "--frames", "5", "--save", "s.sav"])),
            want
        );
        assert_eq!(
            parse_args(&a(&["run", "--save", "s.sav", "--frames", "5", "g.gb"])),
            want
        );
    }

    #[test]
    fn suite_with_defaults_and_frames() {
        assert_eq!(
            parse_args(&a(&["suite", "roms"])),
            Ok(Command::Suite {
                dir: PathBuf::from("roms"),
                frames: 4000,
                skip_missing: false
            })
        );
        assert_eq!(
            parse_args(&a(&["suite", "roms", "--frames", "9"])),
            Ok(Command::Suite {
                dir: PathBuf::from("roms"),
                frames: 9,
                skip_missing: false
            })
        );
        assert_eq!(
            parse_args(&a(&["suite", "roms", "--skip-missing"])),
            Ok(Command::Suite {
                dir: PathBuf::from("roms"),
                frames: 4000,
                skip_missing: true
            })
        );
    }

    #[test]
    fn help_spellings() {
        for h in ["help", "--help", "-h"] {
            assert_eq!(parse_args(&a(&[h])), Ok(Command::Help));
        }
    }

    #[test]
    fn no_arguments() {
        assert_eq!(usage_text(parse_args(&[])), "missing command");
    }

    #[test]
    fn unknown_command() {
        assert_eq!(
            usage_text(parse_args(&a(&["jump"]))),
            "unknown command 'jump'"
        );
    }

    #[test]
    fn missing_rom_and_folder() {
        assert_eq!(usage_text(parse_args(&a(&["run"]))), "missing ROM file");
        assert_eq!(usage_text(parse_args(&a(&["suite"]))), "missing folder");
        assert_eq!(
            usage_text(parse_args(&a(&["run", "--frames", "3"]))),
            "missing ROM file"
        );
    }

    #[test]
    fn flag_without_value() {
        assert_eq!(
            usage_text(parse_args(&a(&["run", "g.gb", "--frames"]))),
            "--frames needs a value"
        );
        assert_eq!(
            usage_text(parse_args(&a(&["run", "g.gb", "--save"]))),
            "--save needs a file"
        );
    }

    #[test]
    fn bad_frame_numbers() {
        for bad in ["0", "-1", "x", "1.5", ""] {
            let m = usage_text(parse_args(&a(&["run", "g.gb", "--frames", bad])));
            assert_eq!(
                m,
                format!("--frames needs a whole number above 0, got '{bad}'")
            );
        }
    }

    #[test]
    fn frames_above_the_cap_are_rejected() {
        let ok = parse_args(&a(&["run", "g.gb", "--frames", "1000000"]));
        assert!(ok.is_ok());
        for big in ["1000001", "99999999"] {
            let m = usage_text(parse_args(&a(&["run", "g.gb", "--frames", big])));
            assert_eq!(m, format!("--frames must be at most 1000000, got '{big}'"));
        }
    }

    #[test]
    fn a_repeated_frames_flag_is_rejected() {
        let m = usage_text(parse_args(&a(&[
            "run", "g.gb", "--frames", "2", "--frames", "3",
        ])));
        assert_eq!(m, "--frames given twice");
        let m = usage_text(parse_args(&a(&[
            "suite", "d", "--frames", "2", "--frames", "2",
        ])));
        assert_eq!(m, "--frames given twice");
    }

    #[test]
    fn skip_missing_is_for_suite_only() {
        assert_eq!(
            usage_text(parse_args(&a(&["run", "g.gb", "--skip-missing"]))),
            "unknown option '--skip-missing'"
        );
    }

    #[test]
    fn unknown_option_and_save_on_suite() {
        assert_eq!(
            usage_text(parse_args(&a(&["run", "g.gb", "--fast"]))),
            "unknown option '--fast'"
        );
        assert_eq!(
            usage_text(parse_args(&a(&["suite", "d", "--save", "x"]))),
            "unknown option '--save'"
        );
    }

    #[test]
    fn extra_positional() {
        assert_eq!(
            usage_text(parse_args(&a(&["run", "a.gb", "b.gb"]))),
            "extra argument 'b.gb'"
        );
    }
}
