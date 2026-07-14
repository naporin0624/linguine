//! Syphon Metal sender, macOS-only. The whole module body is cfg-gated below
//! so callers on other platforms simply don't see this module (see
//! `src/lib.rs`).
#![cfg(target_os = "macos")]

mod ffi;

use std::ffi::CString;
use std::ptr::NonNull;

use crate::error::{SendError, SendStage};
use crate::frame::BgraFrame;
use crate::sender::TextureSender;

/// CPU->Syphon copy strategy, selectable only for A/B benchmarking. The
/// numeric mapping matches the `mode` the bridge dispatches on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendMode {
    /// Allocates a fresh IOSurface + MTLTexture every call.
    PerFrameCopy,
    /// Reuses a cached IOSurface + MTLTexture across calls, reallocated only
    /// on a geometry change. Production default (see `TextureSender::send_frame`).
    PersistentCopy,
}

impl SendMode {
    pub fn code(self) -> u32 {
        match self {
            Self::PerFrameCopy => 0,
            Self::PersistentCopy => 1,
        }
    }
}

/// Sender-only Syphon Metal publisher. Wraps the opaque bridge handle
/// returned by `syphon_bridge_create`.
pub struct SyphonSender {
    handle: NonNull<ffi::SyphonBridgeHandle>,
}

// SAFETY: `SyphonBridgeHandle` owns a `SyphonMetalServer`, an `MTLDevice`,
// an `MTLCommandQueue`, and a cached IOSurface/MTLTexture pair reused across
// sends. `SyphonSender` is not `Clone` and exposes no way to obtain a
// second handle to the same native object, so moving one to another thread
// (e.g. handing it to a dedicated capture/send thread) never creates
// concurrent access from two threads at once. This mirrors the reference
// bridge's own `unsafe impl Send for Sender`.
unsafe impl Send for SyphonSender {}

impl SyphonSender {
    /// Creates a new Syphon Metal server advertised under `server_name`.
    pub fn new(server_name: &str) -> Result<Self, SendError> {
        let c_name = CString::new(server_name).map_err(|err| SendError::SenderCreate {
            name: server_name.to_string(),
            reason: err.to_string(),
        })?;

        // SAFETY: `c_name` is a valid, NUL-terminated C string that stays
        // alive for the duration of this call (it is not dropped until this
        // statement completes). `syphon_bridge_create` copies the bytes into
        // an `NSString` before returning, so it never retains the pointer.
        let raw = unsafe { ffi::syphon_bridge_create(c_name.as_ptr()) };

        let handle = NonNull::new(raw).ok_or_else(|| SendError::SenderCreate {
            name: server_name.to_string(),
            reason: "syphon_bridge_create returned a null handle".to_string(),
        })?;

        Ok(Self { handle })
    }

    /// Sends `frame` using a specific copy strategy. Exposed for A/B
    /// benchmarking (see `examples/bench_syphon_cpu.rs`); production callers
    /// should use `TextureSender::send_frame`, which always selects
    /// `SendMode::PersistentCopy`.
    pub fn send_mode(&mut self, frame: &BgraFrame<'_>, mode: SendMode) -> Result<(), SendError> {
        // SAFETY: `self.handle` was created by `syphon_bridge_create` in
        // `new` and is not destroyed until `Drop::drop` runs (which takes
        // `&mut self`, so it cannot race with this `&mut self` call).
        // `frame.data()` is a valid `&[u8]` spanning at least
        // `frame.stride() * height` bytes — a `BgraFrame` invariant enforced
        // at construction (`BgraFrame::tight`/`with_stride`), so passing
        // `frame.stride()` as `bytes_per_row` never reads past its end. The
        // bridge only reads the buffer for the duration of this call — it
        // copies pixels into a bridge-owned IOSurface (cached across calls)
        // before returning — so no aliasing or use-after-free is possible
        // once this call returns.
        let ok = unsafe {
            ffi::syphon_bridge_send_rgba_mode(
                self.handle.as_ptr(),
                frame.data().as_ptr(),
                frame.width(),
                frame.height(),
                frame.stride(),
                mode.code(),
            )
        };

        if ok {
            Ok(())
        } else {
            // The syphon bridge reports failure only as a boolean, so the
            // failing stage is always the native send call itself; the finer
            // staged codes exist only on the spout side (see spout_bridge.h).
            Err(SendError::SendFrame {
                stage: SendStage::SendFailed,
                detail: "syphon_bridge_send_rgba_mode returned false".to_string(),
            })
        }
    }
}

impl TextureSender for SyphonSender {
    fn send_frame(&mut self, frame: &BgraFrame<'_>) -> Result<(), SendError> {
        self.send_mode(frame, SendMode::PersistentCopy)
    }
}

impl Drop for SyphonSender {
    fn drop(&mut self) {
        // SAFETY: `self.handle` is the handle created in `new` and has not
        // been destroyed yet — `drop` runs at most once per `SyphonSender`
        // and `SyphonSender` is not `Clone`, so no other reference to it
        // can be live concurrently.
        unsafe { ffi::syphon_bridge_destroy(self.handle.as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_rejects_interior_nul() {
        let result = SyphonSender::new("bad\0name");

        assert!(matches!(result, Err(SendError::SenderCreate { .. })));
    }

    #[test]
    fn send_mode_maps_to_bridge_dispatch_codes() {
        assert_eq!(SendMode::PerFrameCopy.code(), 0);
        assert_eq!(SendMode::PersistentCopy.code(), 1);
    }

    #[test]
    #[ignore = "requires a real macOS GPU session; run manually with --ignored"]
    fn send_one_solid_color_frame() {
        let width = 64_u32;
        let height = 64_u32;
        let pixel = [0_u8, 0, 255, 255]; // solid red, BGRA
        let len = usize::try_from(width)
            .and_then(|w| usize::try_from(height).map(|h| w * h * 4))
            .expect("64 * 64 * 4 fits in usize");
        let data: Vec<u8> = pixel.iter().copied().cycle().take(len).collect();
        let frame = BgraFrame::tight(width, height, &data).expect("valid frame");

        let mut sender = SyphonSender::new("linguine-smoke-test").expect("server create");

        sender.send_frame(&frame).expect("send");

        // Give a receiving app a moment to observe the frame before the
        // server is torn down by `sender`'s Drop at the end of this test.
        std::thread::sleep(std::time::Duration::from_secs(5));
    }

    #[test]
    #[ignore = "requires a real macOS GPU session; run manually with --ignored"]
    fn send_frame_with_unaligned_row_stride() {
        // width * 4 = 9832 bytes/row, not a multiple of 16 — reproduces the
        // reported Metal validation crash on a cropped, non-4-aligned width.
        let width = 2458_u32;
        let height = 100_u32;
        let pixel = [0_u8, 0, 255, 255]; // solid red, BGRA
        let len = usize::try_from(width)
            .and_then(|w| usize::try_from(height).map(|h| w * h * 4))
            .expect("2458 * 100 * 4 fits in usize");
        let data: Vec<u8> = pixel.iter().copied().cycle().take(len).collect();
        let frame = BgraFrame::tight(width, height, &data).expect("valid frame");

        let mut sender =
            SyphonSender::new("linguine-smoke-test-unaligned-stride").expect("server create");

        sender.send_frame(&frame).expect("send");

        // Give a receiving app a moment to observe the frame before the
        // server is torn down by `sender`'s Drop at the end of this test.
        std::thread::sleep(std::time::Duration::from_secs(5));
    }

    #[test]
    #[ignore = "requires a real macOS GPU session; run manually with --ignored"]
    fn send_many_frames() {
        let width = 64_u32;
        let height = 64_u32;
        let pixel = [0_u8, 0, 255, 255]; // solid red, BGRA
        let len = usize::try_from(width)
            .and_then(|w| usize::try_from(height).map(|h| w * h * 4))
            .expect("64 * 64 * 4 fits in usize");
        let data: Vec<u8> = pixel.iter().copied().cycle().take(len).collect();
        let frame = BgraFrame::tight(width, height, &data).expect("valid frame");

        let mut sender =
            SyphonSender::new("linguine-smoke-test-many-frames").expect("server create");

        for _ in 0..300 {
            sender.send_frame(&frame).expect("send");
        }
    }

    #[test]
    #[ignore = "requires a real macOS GPU session; run manually with --ignored"]
    fn send_after_resize() {
        fn solid_data(width: u32, height: u32) -> Vec<u8> {
            let pixel = [0_u8, 0, 255, 255]; // solid red, BGRA
            let len = usize::try_from(width)
                .and_then(|w| usize::try_from(height).map(|h| w * h * 4))
                .expect("dimensions fit in usize");
            pixel.iter().copied().cycle().take(len).collect()
        }

        let mut sender = SyphonSender::new("linguine-smoke-test-resize").expect("server create");

        // 640x480 -> 2458x100 (unaligned pitch) -> 640x480: exercises cache
        // reallocation both growing and shrinking, including the aligned-
        // pitch path for a non-4-aligned width.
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
