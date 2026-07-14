//! Spout DirectX sender, Windows-only. The whole module body is cfg-gated
//! below so callers on other platforms simply don't see this module (see
//! `src/lib.rs`).
#![cfg(target_os = "windows")]

mod ffi;

use std::ffi::CString;
use std::ptr::NonNull;

use crate::error::{SendError, SendStage};
use crate::frame::BgraFrame;
use crate::sender::TextureSender;

/// CPU->Spout send strategy, selectable via `send_mode` for A/B
/// benchmarking (see `examples/bench_spout_cpu.rs`). The numeric mapping
/// (`code`) matches the `mode` argument the C++ bridge
/// (`spout_bridge_send_bgra_mode`) dispatches on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendMode {
    /// DYNAMIC staging texture, filled with a row-by-row `memcpy` per
    /// scanline, then `SpoutDX::SendTexture`.
    StagingRowCopy,
    /// `SpoutDX::SendImage`, which uploads the CPU buffer straight into the
    /// shared texture via `UpdateSubresource` (no staging texture).
    /// Production default (see `TextureSender::send_frame`): ~3x faster than both staging
    /// modes on the windows-latest CI runner across all three benchmarked
    /// cases (1080p 2.99x, 4K 3.66x, cropped/unaligned-pitch 3.58x vs. the
    /// `StagingRowCopy` baseline), and the mode E2E-verified against a real
    /// Spout receiver on Windows hardware in gemelli-spout's original
    /// hardware-tested prototype.
    SendImage,
    /// DYNAMIC staging texture, filled with `SpoutCopy`'s SSE2 pitch-aware
    /// line copier instead of a scalar `memcpy` loop, then
    /// `SpoutDX::SendTexture`. Kept selectable for A/B runs: the reference
    /// implementation reported this as its fastest mode at 4K, but that did
    /// not reproduce here — on the windows-latest CI runner it measured only
    /// 0.93x-1.24x vs. the `StagingRowCopy` baseline across all three
    /// benchmarked cases, well behind `SendImage`. The bridge automatically
    /// falls back to a row-by-row `memcpy` for frames whose row pitch is not
    /// a multiple of 16 bytes (e.g. odd crop widths), since SpoutCopy's SSE2
    /// path requires 16-byte-aligned rows.
    StagingSse,
}

impl SendMode {
    pub fn code(self) -> u32 {
        match self {
            Self::StagingRowCopy => 0,
            Self::SendImage => 1,
            Self::StagingSse => 2,
        }
    }
}

/// Sender-only Spout DirectX sender. Wraps the opaque bridge handle
/// returned by `spout_bridge_create`.
pub struct SpoutSender {
    handle: NonNull<ffi::SpoutBridgeHandle>,
}

// SAFETY: `SpoutBridgeHandle` owns a `spoutDX` sender (its D3D11 device and
// immediate context) plus a cached staging texture reused across sends.
// `SpoutSender` is not `Clone` and exposes no way to obtain a second
// handle to the same native object, so moving one to another thread (e.g.
// the capture/send thread) never creates concurrent access from two
// threads at once. Mirrors SyphonSender.
unsafe impl Send for SpoutSender {}

impl SpoutSender {
    /// Creates a new Spout sender advertised under `server_name`.
    ///
    /// Spout sender names live in a fixed 256-byte buffer inside the SDK
    /// (`spoutSenderNames`); names longer than that are truncated by the SDK
    /// before being published, not by this binding.
    pub fn new(server_name: &str) -> Result<Self, SendError> {
        let c_name = CString::new(server_name).map_err(|err| SendError::SenderCreate {
            name: server_name.to_string(),
            reason: err.to_string(),
        })?;

        // SAFETY: `c_name` is a valid, NUL-terminated C string alive for the
        // duration of this call. `spout_bridge_create` copies the name into
        // its own sender before returning; it retains no pointer.
        let raw = unsafe { ffi::spout_bridge_create(c_name.as_ptr()) };

        let handle = NonNull::new(raw).ok_or_else(|| SendError::SenderCreate {
            name: server_name.to_string(),
            reason: "spout_bridge_create returned a null handle".to_string(),
        })?;

        Ok(Self { handle })
    }

    /// Sends `frame` using a specific send strategy. Exposed for A/B
    /// benchmarking; production callers should use `TextureSender::send_frame`, which always
    /// selects `SendMode::SendImage`.
    pub fn send_mode(&mut self, frame: &BgraFrame<'_>, mode: SendMode) -> Result<(), SendError> {
        // SAFETY: `self.handle` was created by `spout_bridge_create` in `new`
        // and is not destroyed until `Drop::drop` (which takes `&mut self`,
        // so it cannot race this `&mut self` call). `frame.data()` is a
        // valid `&[u8]` spanning at least `frame.stride() * height` bytes —
        // a `BgraFrame` invariant enforced at construction
        // (`BgraFrame::tight`/`with_stride`), so passing `frame.stride()` as
        // `pitch` never reads past its end. The bridge copies the pixels
        // into its own staging texture (or straight into the shared texture
        // for `SendImage`) before returning, so no aliasing or
        // use-after-free results.
        let rc = unsafe {
            ffi::spout_bridge_send_bgra_mode(
                self.handle.as_ptr(),
                frame.data().as_ptr(),
                frame.width(),
                frame.height(),
                frame.stride(),
                mode.code(),
            )
        };

        if rc == 0 { Ok(()) } else { Err(bridge_send_error(rc)) }
    }
}

impl TextureSender for SpoutSender {
    fn send_frame(&mut self, frame: &BgraFrame<'_>) -> Result<(), SendError> {
        self.send_mode(frame, SendMode::SendImage)
    }
}

impl Drop for SpoutSender {
    fn drop(&mut self) {
        // SAFETY: `self.handle` is the handle created in `new` and has not
        // been destroyed yet — `drop` runs at most once per `SpoutSender`
        // and it is not `Clone`, so no other reference to it can be live
        // concurrently.
        unsafe { ffi::spout_bridge_destroy(self.handle.as_ptr()) };
    }
}

/// Maps a `spout_bridge_send_bgra_mode` return code (see `spout_bridge.h`)
/// to the failing `SendStage` plus a detail message, so callers can branch
/// on the typed stage while a `SendError::SendFrame` reported from the
/// field is still enough to tell which part of the native bridge failed
/// without reproducing on Windows hardware.
fn bridge_send_error(code: i32) -> SendError {
    let (stage, explanation) = match code {
        -1 => (
            SendStage::BadArguments,
            "bad arguments (null handle/pixels, zero width/height, or pitch < width*4)",
        ),
        -2 => (
            SendStage::Uninitialized,
            "bridge handle not initialized (DirectX11/sender setup incomplete)",
        ),
        -3 => (SendStage::StagingAlloc, "staging texture allocation failed"),
        -4 => (SendStage::MapFailed, "Map() of the staging texture failed"),
        -5 => (SendStage::SendFailed, "the underlying SpoutDX send call failed"),
        other => (SendStage::Unknown(other), "unknown bridge error"),
    };
    SendError::SendFrame {
        stage,
        detail: format!("spout_bridge_send_bgra_mode returned {code} ({explanation})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_rejects_interior_nul() {
        let result = SpoutSender::new("bad\0name");

        assert!(matches!(result, Err(SendError::SenderCreate { .. })));
    }

    #[test]
    fn send_mode_maps_to_bridge_dispatch_codes() {
        assert_eq!(SendMode::StagingRowCopy.code(), 0);
        assert_eq!(SendMode::SendImage.code(), 1);
        assert_eq!(SendMode::StagingSse.code(), 2);
    }

    #[test]
    fn bridge_codes_map_to_send_stages() {
        let cases = [
            (-1, SendStage::BadArguments),
            (-2, SendStage::Uninitialized),
            (-3, SendStage::StagingAlloc),
            (-4, SendStage::MapFailed),
            (-5, SendStage::SendFailed),
            (-9, SendStage::Unknown(-9)),
        ];

        for (code, expected) in cases {
            match bridge_send_error(code) {
                SendError::SendFrame { stage, detail } => {
                    assert_eq!(stage, expected);
                    assert!(detail.contains(&format!("returned {code}")));
                }
                other => panic!("expected SendFrame for code {code}, got {other:?}"),
            }
        }
    }

    #[test]
    #[ignore = "requires a Windows machine with a Spout receiver"]
    fn send_one_solid_color_frame() {
        let width = 64_u32;
        let height = 64_u32;
        let pixel = [0_u8, 0, 255, 255]; // solid red, BGRA
        let len = usize::try_from(width)
            .and_then(|w| usize::try_from(height).map(|h| w * h * 4))
            .expect("64 * 64 * 4 fits in usize");
        let data: Vec<u8> = pixel.iter().copied().cycle().take(len).collect();
        let frame = BgraFrame::tight(width, height, &data).expect("valid frame");

        let mut sender = SpoutSender::new("linguine-spout-smoke").expect("server create");
        sender.send_frame(&frame).expect("send");

        // Give a receiver a moment to observe the frame before Drop tears the
        // sender down.
        std::thread::sleep(std::time::Duration::from_secs(5));
    }

    #[test]
    #[ignore = "requires a Windows machine with a Spout receiver"]
    fn send_frame_with_unaligned_row_stride() {
        // width * 4 = 9832 bytes/row, not a multiple of 16 — mirrors the
        // syphon crate's regression case for a cropped, non-4-aligned width.
        let width = 2458_u32;
        let height = 100_u32;
        let pixel = [0_u8, 0, 255, 255]; // solid red, BGRA
        let len = usize::try_from(width)
            .and_then(|w| usize::try_from(height).map(|h| w * h * 4))
            .expect("2458 * 100 * 4 fits in usize");
        let data: Vec<u8> = pixel.iter().copied().cycle().take(len).collect();
        let frame = BgraFrame::tight(width, height, &data).expect("valid frame");

        let mut sender =
            SpoutSender::new("linguine-spout-smoke-unaligned-stride").expect("server create");
        sender.send_frame(&frame).expect("send");

        std::thread::sleep(std::time::Duration::from_secs(5));
    }

    #[test]
    #[ignore = "requires a Windows machine with a Spout receiver"]
    fn send_after_resize() {
        fn solid_data(width: u32, height: u32) -> Vec<u8> {
            let pixel = [0_u8, 0, 255, 255]; // solid red, BGRA
            let len = usize::try_from(width)
                .and_then(|w| usize::try_from(height).map(|h| w * h * 4))
                .expect("dimensions fit in usize");
            pixel.iter().copied().cycle().take(len).collect()
        }

        let mut sender = SpoutSender::new("linguine-spout-smoke-resize").expect("server create");

        // 640x480 -> 2458x100 (unaligned pitch) -> 640x480: exercises staging
        // texture reallocation both growing and shrinking.
        let first = solid_data(640, 480);
        let frame = BgraFrame::tight(640, 480, &first).expect("valid frame");
        sender.send_frame(&frame).expect("send 640x480");

        let second = solid_data(2458, 100);
        let frame = BgraFrame::tight(2458, 100, &second).expect("valid frame");
        sender.send_frame(&frame).expect("send 2458x100");

        let third = solid_data(640, 480);
        let frame = BgraFrame::tight(640, 480, &third).expect("valid frame");
        sender.send_frame(&frame).expect("send 640x480 again");
    }
}
