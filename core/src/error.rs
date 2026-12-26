use std::fmt;

/// Why something couldn't be fetched.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// No answer came: there is no connection, or it was lost.
    Network(String),
    /// The server answered with this HTTP status.
    Status(u16),
    /// The answer isn't laid out the way we know, which happens when YouTube changes it.
    Unreadable(String),
    /// YouTube doesn't let this be played, with the reason it gives.
    Unavailable(String),
    /// YouTube takes us for a bot, with the reason it gives. It passes: the same is often answered a
    /// moment later.
    Refused(String),
    /// It was told to stop.
    Stopped,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    pub(crate) fn unreadable(what: impl Into<String>) -> Self {
        Self::Unreadable(what.into())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Network(reason) => write!(f, "no answer: {reason}"),
            Self::Status(status) => write!(f, "the server answered {status}"),
            Self::Unreadable(what) => write!(f, "couldn't read the answer: {what}"),
            Self::Unavailable(reason) => write!(f, "not available: {reason}"),
            Self::Refused(reason) => write!(f, "refused: {reason}"),
            Self::Stopped => write!(f, "stopped"),
        }
    }
}

impl std::error::Error for Error {}

impl From<ureq::Error> for Error {
    fn from(error: ureq::Error) -> Self {
        match error {
            ureq::Error::StatusCode(status) => Self::Status(status),
            other => Self::Network(other.to_string()),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Unreadable(error.to_string())
    }
}

impl From<serde_json::Error> for Error {
    fn from(error: serde_json::Error) -> Self {
        Self::Unreadable(error.to_string())
    }
}
