use crate::error::CliError;
use std::fs::OpenOptions;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// ROM cap.
pub const MAX_ROM_BYTES: u64 = 8 * 1024 * 1024;
/// Save cap.
pub const MAX_SAVE_BYTES: u64 = 128 * 1024;

fn shown(path: &Path) -> String {
    path.display().to_string()
}

fn io_err(path: &Path, e: &std::io::Error) -> CliError {
    CliError::io(&shown(path), e)
}

fn too_large(path: &Path, max: u64) -> CliError {
    CliError::TooLarge {
        path: shown(path),
        max,
    }
}

/// Capped read.
pub fn read_capped(path: &Path, max: u64) -> Result<Vec<u8>, CliError> {
    let file = std::fs::File::open(path).map_err(|e| io_err(path, &e))?;
    let meta = file.metadata().map_err(|e| io_err(path, &e))?;
    if meta.len() > max {
        return Err(too_large(path, max));
    }
    let mut bytes = Vec::new();
    file.take(max + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| io_err(path, &e))?;
    if bytes.len() as u64 > max {
        return Err(too_large(path, max));
    }
    Ok(bytes)
}

/// Save checks.
pub fn check_save_path(save: &Path, rom: &Path) -> Result<(), CliError> {
    match std::fs::symlink_metadata(save) {
        Ok(meta) => {
            if meta.file_type().is_symlink() {
                return Err(CliError::Io {
                    path: shown(save),
                    message: "save path is a symlink".to_string(),
                });
            }
            if !meta.is_file() {
                return Err(CliError::Io {
                    path: shown(save),
                    message: "save path is not a regular file".to_string(),
                });
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(io_err(save, &e)),
    }
    let rom_real = std::fs::canonicalize(rom).map_err(|e| io_err(rom, &e))?;
    if resolve(save)? == rom_real {
        return Err(CliError::Usage(
            "--save must not be the ROM file".to_string(),
        ));
    }
    Ok(())
}

fn resolve(path: &Path) -> Result<PathBuf, CliError> {
    if let Ok(real) = std::fs::canonicalize(path) {
        return Ok(real);
    }
    let name = path.file_name().unwrap_or_default();
    let parent = match path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p,
        _ => Path::new("."),
    };
    match std::fs::canonicalize(parent) {
        Ok(real) => Ok(real.join(name)),
        Err(e) => Err(io_err(path, &e)),
    }
}

/// Read save.
pub fn read_save(path: &Path) -> Result<Option<Vec<u8>>, CliError> {
    match std::fs::symlink_metadata(path) {
        Ok(_) => read_capped(path, MAX_SAVE_BYTES).map(Some),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(io_err(path, &e)),
    }
}

/// Atomic write.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), CliError> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let temp = path.with_file_name(format!(".{name}.tmp{}", std::process::id()));
    let result = write_temp(&temp, bytes).and_then(|_| std::fs::rename(&temp, path));
    if let Err(e) = result {
        let _ = std::fs::remove_file(&temp);
        return Err(io_err(path, &e));
    }
    Ok(())
}

fn write_temp(temp: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let _ = std::fs::remove_file(temp);
    let mut f = OpenOptions::new().write(true).create_new(true).open(temp)?;
    f.write_all(bytes)?;
    f.sync_all()
}
