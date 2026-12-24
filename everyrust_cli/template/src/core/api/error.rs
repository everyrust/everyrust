use everyrust_ui::http::HttpError;

/// Why a request failed, in the way that a screen needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApiError {
    /// No connection, or no answer in time.
    Offline,
    /// The user has to sign in.
    SignedOut,
    /// The server refused the request with this status.
    Refused(u16),
    /// The answer was not what the app expects.
    Unexpected,
}

impl From<HttpError> for ApiError {
    fn from(error: HttpError) -> Self {
        match (error.code(), error) {
            (Some(401), _) => Self::SignedOut,
            (Some(code), _) => Self::Refused(code),
            (None, HttpError::Io(_) | HttpError::Timeout) => Self::Offline,
            (None, _) => Self::Unexpected,
        }
    }
}
