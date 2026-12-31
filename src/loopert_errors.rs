use thiserror::Error;

#[derive(Debug, Error)]
pub enum LoopertError {
    #[error("no device found")]
    NoDevice,

    #[error("mount failed: {0}")]
    MountFailed(String),

    #[error("unmount failed: {0}")]
    UnmountFailed(String),

    #[error("no video file on the drive")]
    NoVideo,

    #[error("no media player configured")]
    NoPlayer,

    #[error(transparent)]
    Io(#[from] std::io::Error),

    /// Failures from the player or sync backends that `main` doesn't need to match on.
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

pub type LResult<T> = std::result::Result<T, LoopertError>;