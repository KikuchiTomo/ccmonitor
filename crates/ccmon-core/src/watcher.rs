use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum WatcherError {
    #[error("io: {0}")]
    Io(#[from] std::io::Error),
    #[error("parse: {0}")]
    Parse(String),
    #[error("backend unavailable: {0}")]
    Unavailable(String),
    #[error("{0}")]
    Other(String),
}

pub type WatcherResult<T> = Result<T, WatcherError>;

#[async_trait]
pub trait Watcher: Send + Sync {
    type Item: Send;
    /// Human-readable name shown in the status bar when reporting errors.
    fn name(&self) -> &'static str;
    async fn snapshot(&self) -> WatcherResult<Vec<Self::Item>>;
}
