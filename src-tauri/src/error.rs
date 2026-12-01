use serde::Serialize;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("Ungültige Eingabe ({field}): {message}")]
    Validation { field: String, message: String },
    #[error("Nicht gefunden: {0}")]
    NotFound(String),
    #[error("Konflikt: {0}")]
    Conflict(String),
    #[error("Migrationsfehler: {0}")]
    Migration(String),
    #[error("Datenbankfehler: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("Verbindungspool-Fehler: {0}")]
    Pool(#[from] r2d2::Error),
    #[error("Ein-/Ausgabefehler: {0}")]
    Io(#[from] std::io::Error),
    #[error("Serialisierungsfehler: {0}")]
    Json(#[from] serde_json::Error),
}

impl CoreError {
    pub fn validation(field: impl Into<String>, message: impl Into<String>) -> Self {
        Self::Validation {
            field: field.into(),
            message: message.into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
pub enum ErrorCode {
    Validation,
    NotFound,
    Conflict,
    Database,
    Io,
    PlatformUnsupported,
}

/// Einheitliches, serialisierbares Fehlerobjekt für alle IPC-Commands.
#[derive(Debug, Clone, Serialize, specta::Type)]
pub struct IpcError {
    pub code: ErrorCode,
    pub message: String,
    pub field: Option<String>,
}

impl From<CoreError> for IpcError {
    fn from(err: CoreError) -> Self {
        let message = err.to_string();
        let (code, field) = match err {
            CoreError::Validation { field, .. } => (ErrorCode::Validation, Some(field)),
            CoreError::NotFound(_) => (ErrorCode::NotFound, None),
            CoreError::Conflict(_) => (ErrorCode::Conflict, None),
            CoreError::Io(_) => (ErrorCode::Io, None),
            CoreError::Migration(_)
            | CoreError::Database(_)
            | CoreError::Pool(_)
            | CoreError::Json(_) => (ErrorCode::Database, None),
        };
        Self {
            code,
            message,
            field,
        }
    }
}
