//! Shared-texture sender bridges: Syphon (macOS) and Spout (Windows) behind
//! one BGRA API. See the crate README for provenance and setup.

mod error;
mod frame;
pub mod metrics;
mod sender;
#[cfg(target_os = "windows")]
pub mod spout;
pub mod syphon;

pub use error::{SendError, SendStage};
pub use frame::{BgraFrame, FrameError};
pub use sender::TextureSender;
