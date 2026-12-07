use serde::Serialize;

/// Mirrors the frontend `AppErrorCode` union so the browser transport can reuse
/// `src/platform/tauri/errors.ts` without changes.
///
/// The desktop-only variants are kept even though the web host never produces
/// them: the frontend switches on the full union, and dropping them would make
/// its type narrower than what the wire can carry.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
#[allow(dead_code)]
pub enum ErrorCode {
    Database,
    Io,
    Json,
    PersistenceInvalidData,
    RegistryPolicyInvalid,
    WebClient,
    UpdateArtifactInvalid,
    VrchatApi,
    AuthInteractionRequired,
    AuthSessionInvalidated,
    IntegrationApiPortInUse,
    IntegrationApiBind,
    FeedLogger,
    Custom,
}

/// Wire shape of a failed command, identical to Tauri's `AppErrorPayload`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: ErrorCode,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sqlite_category: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status_code: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub feed_logger_code: Option<String>,
}

#[derive(Clone, Debug)]
pub struct WebError {
    payload: ErrorPayload,
    unavailable: bool,
}

impl WebError {
    pub fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            payload: ErrorPayload {
                code,
                message: message.into(),
                sqlite_category: None,
                status_code: None,
                port: None,
                feed_logger_code: None,
            },
            unavailable: false,
        }
    }

    pub fn custom(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Custom, message)
    }

    pub fn json(message: impl Into<String>) -> Self {
        Self::new(ErrorCode::Json, message)
    }

    pub fn unavailable(command: &str) -> Self {
        let mut error = Self::custom(format!(
            "Command `{command}` is not available in the read-only web host."
        ));
        error.unavailable = true;
        error
    }

    pub fn payload(&self) -> &ErrorPayload {
        &self.payload
    }

    /// `true` when the command exists on the desktop host but is intentionally
    /// not served here, so the transport answers 501 instead of 400.
    pub fn is_unavailable(&self) -> bool {
        self.unavailable
    }

    fn with_sqlite_category(mut self, category: Option<&'static str>) -> Self {
        self.payload.sqlite_category = category;
        self
    }

    fn with_status_code(mut self, status_code: Option<i32>) -> Self {
        self.payload.status_code = status_code;
        self
    }
}

impl std::fmt::Display for WebError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.payload.message)
    }
}

impl std::error::Error for WebError {}

impl From<serde_json::Error> for WebError {
    fn from(error: serde_json::Error) -> Self {
        Self::json(format!("JSON error: {error}"))
    }
}

impl From<std::io::Error> for WebError {
    fn from(error: std::io::Error) -> Self {
        Self::new(ErrorCode::Io, format!("IO error: {error}"))
    }
}

impl From<vrcx_0_application_core::Error> for WebError {
    fn from(error: vrcx_0_application_core::Error) -> Self {
        use vrcx_0_application_core::Error as CoreError;
        match error {
            CoreError::Database(message) => {
                Self::new(ErrorCode::Database, format!("Database error: {message}"))
            }
            CoreError::Sqlite { message, category } => {
                Self::new(ErrorCode::Database, format!("Database error: {message}"))
                    .with_sqlite_category(category.map(sqlite_category_name))
            }
            CoreError::Io(error) => Self::new(ErrorCode::Io, format!("IO error: {error}")),
            CoreError::Json(error) => Self::json(format!("JSON error: {error}")),
            CoreError::UpdateArtifactInvalid(message) => Self::new(
                ErrorCode::UpdateArtifactInvalid,
                format!("Update artifact is invalid: {message}"),
            ),
            CoreError::PersistenceInvalidData(message) => {
                Self::new(ErrorCode::PersistenceInvalidData, message)
            }
            CoreError::RegistryPolicyInvalid(message) => {
                Self::new(ErrorCode::RegistryPolicyInvalid, message)
            }
            CoreError::WebClient(message) => Self::new(ErrorCode::WebClient, message),
            CoreError::VrchatApi {
                status_code,
                message,
            } => Self::new(ErrorCode::VrchatApi, message).with_status_code(Some(status_code)),
            CoreError::Custom(message) => Self::custom(message),
        }
    }
}

impl From<vrcx_0_persistence::Error> for WebError {
    fn from(error: vrcx_0_persistence::Error) -> Self {
        use vrcx_0_persistence::Error as PersistenceError;
        match error {
            PersistenceError::Database(message) => {
                Self::new(ErrorCode::Database, format!("Database error: {message}"))
            }
            PersistenceError::Sqlite { message, category } => {
                Self::new(ErrorCode::Database, format!("Database error: {message}"))
                    .with_sqlite_category(category.map(sqlite_category_name))
            }
            PersistenceError::Io(error) => Self::new(ErrorCode::Io, format!("IO error: {error}")),
            PersistenceError::Json(error) => Self::json(format!("JSON error: {error}")),
            PersistenceError::InvalidData(message) => {
                Self::new(ErrorCode::PersistenceInvalidData, message)
            }
            PersistenceError::Custom(message) => Self::custom(message),
        }
    }
}

impl From<vrcx_0_platform::Error> for WebError {
    fn from(error: vrcx_0_platform::Error) -> Self {
        use vrcx_0_platform::Error as PlatformError;
        match error {
            PlatformError::Io(error) => Self::new(ErrorCode::Io, format!("IO error: {error}")),
            PlatformError::Json(error) => Self::json(format!("JSON error: {error}")),
            PlatformError::RegistryPolicyInvalid(message) => {
                Self::new(ErrorCode::RegistryPolicyInvalid, message)
            }
            PlatformError::Custom(message) => Self::custom(message),
        }
    }
}

impl From<vrcx_0_composition::Error> for WebError {
    fn from(error: vrcx_0_composition::Error) -> Self {
        match error {
            vrcx_0_composition::Error::Application(error) => error.into(),
            vrcx_0_composition::Error::AuthInteractionRequired(reason) => {
                Self::new(ErrorCode::AuthInteractionRequired, reason)
            }
            vrcx_0_composition::Error::AuthSessionInvalidated {
                reason,
                status_code,
            } => Self::new(ErrorCode::AuthSessionInvalidated, reason).with_status_code(status_code),
        }
    }
}

fn sqlite_category_name(category: vrcx_0_contracts::SqliteErrorCategory) -> &'static str {
    use vrcx_0_contracts::SqliteErrorCategory;
    match category {
        SqliteErrorCategory::Malformed => "malformed",
        SqliteErrorCategory::DiskFull => "disk_full",
        SqliteErrorCategory::Locked => "locked",
        SqliteErrorCategory::IoError => "io_error",
    }
}
