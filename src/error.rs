//! Errors returned by `TextureSender` implementations.

use std::fmt;

/// Where a send failed inside the native bridge. Closed set — the bridges
/// report staged codes (see `cpp/spout_bridge.h`), so callers can branch on
/// the failing stage without string matching.
///
/// `Unknown` carries the raw bridge code as its own variant instead of being
/// folded into `SendFailed`: a code outside the documented set means the
/// binding and the bridge disagree about the protocol (version skew), which
/// is a different failure from a documented send failure, and the raw code
/// must survive for diagnosis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SendStage {
    /// Preconditions rejected before any native work (spout code -1: null
    /// handle/pixels, zero width/height, or pitch < width*4).
    BadArguments,
    /// The bridge handle's native setup never completed (spout code -2).
    Uninitialized,
    /// Staging texture allocation failed (spout code -3).
    StagingAlloc,
    /// Map() of the staging texture failed (spout code -4).
    MapFailed,
    /// The underlying native send call failed (spout code -5, or the syphon
    /// bridge returning false — its only failure signal).
    SendFailed,
    /// A bridge code outside the documented set.
    Unknown(i32),
}

impl fmt::Display for SendStage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BadArguments => f.write_str("argument validation"),
            Self::Uninitialized => f.write_str("bridge initialization"),
            Self::StagingAlloc => f.write_str("staging-texture allocation"),
            Self::MapFailed => f.write_str("staging-texture map"),
            Self::SendFailed => f.write_str("the native send call"),
            Self::Unknown(code) => write!(f, "an unknown bridge stage (code {code})"),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SendError {
    #[error("failed to create texture sender \"{name}\": {reason}")]
    SenderCreate { name: String, reason: String },
    #[error("failed to send frame during {stage}: {detail}")]
    SendFrame { stage: SendStage, detail: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn send_frame_display_names_the_stage() {
        let err = SendError::SendFrame {
            stage: SendStage::StagingAlloc,
            detail: "spout_bridge_send_bgra_mode returned -3 (staging texture allocation failed)"
                .to_string(),
        };

        assert_eq!(
            err.to_string(),
            "failed to send frame during staging-texture allocation: \
             spout_bridge_send_bgra_mode returned -3 (staging texture allocation failed)"
        );
    }

    #[test]
    fn unknown_stage_display_carries_the_code() {
        assert_eq!(SendStage::Unknown(-9).to_string(), "an unknown bridge stage (code -9)");
    }
}
