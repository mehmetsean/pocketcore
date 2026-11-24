use pocketcore_core::CartError;
use std::fmt;

/// Usage exit.
pub const EXIT_USAGE: i32 = 2;
/// File exit.
pub const EXIT_IO: i32 = 3;
/// ROM exit.
pub const EXIT_CART: i32 = 4;
/// Save exit.
pub const EXIT_SAVE: i32 = 5;

/// Runner errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliError {
    /// Bad arguments.
    Usage(String),
    /// File problem.
    Io {
        /// Path involved.
        path: String,
        /// System message.
        message: String,
    },
    /// Too big.
    TooLarge {
        /// Path involved.
        path: String,
        /// Size cap.
        max: u64,
    },
    /// Cartridge rejected.
    Cart(CartError),
    /// Save rejected.
    Save(CartError),
}

impl CliError {
    /// Exit code.
    pub fn exit_code(&self) -> i32 {
        match self {
            CliError::Usage(_) => EXIT_USAGE,
            CliError::Io { .. } | CliError::TooLarge { .. } => EXIT_IO,
            CliError::Cart(_) => EXIT_CART,
            CliError::Save(_) => EXIT_SAVE,
        }
    }

    pub(crate) fn io(path: &str, e: &std::io::Error) -> CliError {
        CliError::Io {
            path: path.to_string(),
            message: e.to_string(),
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::Usage(m) => write!(f, "usage error: {m}"),
            CliError::Io { path, message } => write!(f, "file error: {path}: {message}"),
            CliError::TooLarge { path, max } => {
                write!(f, "file error: {path}: larger than {max} bytes")
            }
            CliError::Cart(e) => write!(f, "bad ROM: {e}"),
            CliError::Save(e) => write!(f, "bad save: {e}"),
        }
    }
}

impl std::error::Error for CliError {}
