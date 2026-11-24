use crate::error::CliError;
use crate::files::{read_capped, MAX_ROM_BYTES};
use crate::machine::Machine;
use std::io::Write;
use std::path::Path;

/// One table row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SuiteRow {
    /// File name.
    pub name: String,
    /// Outcome.
    pub result: &'static str,
    /// Why.
    pub detail: String,
}

fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c == '|' || c.is_control() { ' ' } else { c })
        .collect()
}

fn judge(name: String, rom: &[u8], frames: u64) -> SuiteRow {
    let mut m = match Machine::new(rom, None) {
        Ok(m) => m,
        Err(e) => {
            return SuiteRow {
                name,
                result: "error",
                detail: clean(&e.to_string()),
            }
        }
    };
    m.run(frames, true);
    let (result, detail) = match m.verdict() {
        Some(v) if v.passed() => ("pass", v.detail().to_string()),
        Some(v) => ("fail", v.detail().to_string()),
        None => ("timeout", format!("no verdict in {frames} frames")),
    };
    SuiteRow {
        name,
        result,
        detail: clean(&detail),
    }
}

fn out_err(e: std::io::Error) -> CliError {
    CliError::io("output", &e)
}

/// Run folder.
pub fn run_suite(
    dir: &Path,
    frames: u64,
    skip_missing: bool,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let shown = dir.display().to_string();
    if !dir.is_dir() {
        if skip_missing {
            writeln!(out, "skipped: folder not found: {shown}").map_err(out_err)?;
            return Ok(());
        }
        return Err(CliError::Io {
            path: shown,
            message: "folder not found".to_string(),
        });
    }
    let entries = std::fs::read_dir(dir).map_err(|e| CliError::io(&shown, &e))?;
    let mut files = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| CliError::io(&shown, &e))?;
        let path = entry.path();
        let is_gb = path
            .extension()
            .and_then(|x| x.to_str())
            .is_some_and(|x| x.eq_ignore_ascii_case("gb"));
        let plain_file = std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file());
        if is_gb && plain_file {
            files.push(path);
        }
    }
    files.sort();
    let mut rows = Vec::new();
    for path in files {
        let name = clean(&path.file_name().unwrap_or_default().to_string_lossy());
        let row = match read_capped(&path, MAX_ROM_BYTES) {
            Ok(rom) => judge(name, &rom, frames),
            Err(e) => SuiteRow {
                name,
                result: "error",
                detail: clean(&e.to_string()),
            },
        };
        rows.push(row);
    }
    writeln!(out, "| ROM | Result | Detail |").map_err(out_err)?;
    writeln!(out, "| --- | --- | --- |").map_err(out_err)?;
    for r in &rows {
        writeln!(out, "| {} | {} | {} |", r.name, r.result, r.detail).map_err(out_err)?;
    }
    let passed = rows.iter().filter(|r| r.result == "pass").count();
    writeln!(out, "\nPassed {} of {}.", passed, rows.len()).map_err(out_err)?;
    Ok(())
}
