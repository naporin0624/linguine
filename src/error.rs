//! Errors returned by `TextureSender` implementations.

#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error("failed to create texture sender \"{name}\": {reason}")]
    SenderCreate { name: String, reason: String },
    #[error("failed to send frame: {reason}")]
    SendFrame { reason: String },
}
