//! Runner for pocketcore-core: one ROM or a folder of test ROMs.

mod args;
mod error;
mod machine;
mod suite;

pub use args::{parse_args, Command, DEFAULT_RUN_FRAMES, DEFAULT_SUITE_FRAMES, USAGE};
pub use error::{CliError, EXIT_CART, EXIT_IO, EXIT_SAVE, EXIT_USAGE};
pub use machine::{fnv1a, Machine, Verdict, FRAME_CYCLES};
pub use suite::{run_suite, SuiteRow};

use std::io::Write;
use std::path::Path;

/// Run result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunReport {
    /// Cartridge title.
    pub title: String,
    /// M-cycles run.
    pub cycles: u64,
    /// Screen hash.
    pub hash: u64,
    /// Serial bytes.
    pub serial: Vec<u8>,
    /// Battery bytes.
    pub save: Option<Vec<u8>>,
}

/// Run bytes.
pub fn run_rom(rom: &[u8], frames: u64, save: Option<&[u8]>) -> Result<RunReport, CliError> {
    let mut m = Machine::new(rom, save)?;
    m.run(frames, false);
    Ok(RunReport {
        title: m.title(),
        cycles: m.cycles(),
        hash: m.frame_hash(),
        serial: m.serial().to_vec(),
        save: m.battery_save(),
    })
}

fn read_file(path: &Path) -> Result<Vec<u8>, CliError> {
    std::fs::read(path).map_err(|e| CliError::io(&path.display().to_string(), &e))
}

fn read_save(path: &Path) -> Result<Option<Vec<u8>>, CliError> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(CliError::io(&path.display().to_string(), &e)),
    }
}

fn out_err(e: std::io::Error) -> CliError {
    CliError::io("output", &e)
}

fn command_run(
    rom: &Path,
    frames: u64,
    save: Option<&Path>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let bytes = read_file(rom)?;
    let old = match save {
        Some(p) => read_save(p)?,
        None => None,
    };
    let r = run_rom(&bytes, frames, old.as_deref())?;
    writeln!(out, "title: {}", r.title).map_err(out_err)?;
    writeln!(out, "cycles: {}", r.cycles).map_err(out_err)?;
    writeln!(out, "framebuffer: fnv1a64 {:016x}", r.hash).map_err(out_err)?;
    let text = String::from_utf8_lossy(&r.serial).into_owned();
    writeln!(out, "serial: {text:?}").map_err(out_err)?;
    if let Some(p) = save {
        match &r.save {
            Some(bytes) => {
                std::fs::write(p, bytes).map_err(|e| CliError::io(&p.display().to_string(), &e))?;
                writeln!(out, "save: wrote {} bytes", bytes.len()).map_err(out_err)?;
            }
            None => writeln!(out, "save: skipped, no battery").map_err(out_err)?,
        }
    }
    Ok(())
}

/// Run command.
pub fn execute(cmd: &Command, out: &mut dyn Write) -> Result<(), CliError> {
    match cmd {
        Command::Help => writeln!(out, "{USAGE}").map_err(out_err),
        Command::Run { rom, frames, save } => command_run(rom, *frames, save.as_deref(), out),
        Command::Suite { dir, frames } => run_suite(dir, *frames, out),
    }
}

/// Whole program.
pub fn main_with(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> i32 {
    let result = parse_args(args).and_then(|cmd| execute(&cmd, out));
    match result {
        Ok(()) => 0,
        Err(e) => {
            let _ = writeln!(err, "{e}");
            if let CliError::Usage(_) = e {
                let _ = writeln!(err, "{USAGE}");
            }
            e.exit_code()
        }
    }
}
