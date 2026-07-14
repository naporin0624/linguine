//! Shared-texture sender bridges: Syphon (macOS) and Spout (Windows) behind
//! one BGRA API. See the crate README for provenance and setup.

mod error;
mod frame;
pub mod metrics;
mod sender;
pub mod syphon;

pub use error::SendError;
pub use frame::{BgraFrame, FrameError};
pub use sender::TextureSender;

// The Spout (Windows) backend is added in a later stage.
