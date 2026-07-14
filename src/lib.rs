//! Shared-texture sender bridges: Syphon (macOS) and Spout (Windows) behind
//! one BGRA API. See the crate README for provenance and setup.

mod error;
mod frame;
pub mod metrics;
mod sender;

pub use error::SendError;
pub use frame::{BgraFrame, FrameError};
pub use sender::TextureSender;

// Platform backends (`syphon`, `spout`) are added in later stages.
