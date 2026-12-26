/// Every failure the CLI can report. Each class maps to a stable exit code.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("{0}")]
    Usage(String),
    #[error("configuration: {0}")]
    Config(String),
    #[error("API returned HTTP {status}: {message}")]
    Api { status: u16, message: String },
    #[error("request failed: {}", chain(.0))]
    Http(#[from] reqwest::Error),
    #[error("I/O: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("aborted")]
    Aborted,
}

fn chain(e: &dyn std::error::Error) -> String {
    let mut text = e.to_string();
    let mut source = e.source();
    while let Some(inner) = source {
        text.push_str(&format!(": {inner}"));
        source = inner.source();
    }
    text
}

impl Error {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::Usage(_) | Self::Config(_) => 2,
            Self::Api { status: 401 | 403, .. } => 3,
            Self::Api { status: 404, .. } => 4,
            Self::Api { status: 409 | 422, .. } => 5,
            Self::Http(_) => 6,
            Self::Aborted => 7,
            _ => 1,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
