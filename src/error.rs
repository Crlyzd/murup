use thiserror::Error;

/// Typed error surface for all Murup subsystems.
#[derive(Debug, Error)]
pub enum MurupError {
    #[error("WinRT error: {0}")]
    WinRt(#[from] windows::core::Error),

    #[error("Win32 error ({context}): {detail}")]
    Win32 { context: &'static str, detail: String },

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("Tray error: {0}")]
    Tray(String),

    #[error("UI error: {0}")]
    Ui(String),

    #[error("Administrator permission required: {0}")]
    PermissionDenied(String),

    #[error("Unsupported platform or feature: {0}")]
    Unsupported(String),

    #[error("Update error: {0}")]
    Update(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

pub type Result<T> = std::result::Result<T, MurupError>;

