//! BGRA8 frame view over caller-owned memory.
//!
//! Layout: row-major BGRA8, `stride` bytes between the start of consecutive
//! rows (`stride >= width * 4`; padding bytes past `width * 4` on each row
//! are ignored). The view spans `stride * (height - 1) + width * 4` bytes of
//! `data`, starting at offset 0 — trailing bytes past that span are allowed
//! (the caller may hand over a larger buffer than one frame needs).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BgraFrame<'a> {
    data: &'a [u8],
    width: u32,
    height: u32,
    stride: u32,
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum FrameError {
    #[error("frame dimensions must be non-zero (got {width}x{height})")]
    ZeroDimension { width: u32, height: u32 },
    #[error("stride {stride} is less than width * 4 = {min}")]
    StrideTooSmall { stride: u32, min: u32 },
    #[error("data length {actual} is shorter than the {expected} bytes the frame spans")]
    DataTooShort { expected: usize, actual: usize },
}

impl<'a> BgraFrame<'a> {
    /// Builds a frame over a tightly-packed buffer (`stride == width * 4`).
    pub fn tight(width: u32, height: u32, data: &'a [u8]) -> Result<Self, FrameError> {
        let stride = width.saturating_mul(4);
        Self::with_stride(width, height, stride, data)
    }

    /// Builds a frame over a buffer whose rows may carry trailing padding.
    pub fn with_stride(
        width: u32,
        height: u32,
        stride: u32,
        data: &'a [u8],
    ) -> Result<Self, FrameError> {
        if width == 0 || height == 0 {
            return Err(FrameError::ZeroDimension { width, height });
        }

        let min_stride = u64::from(width) * 4;
        if u64::from(stride) < min_stride {
            let min = width.saturating_mul(4);
            return Err(FrameError::StrideTooSmall { stride, min });
        }

        // `height - 1` is safe: the zero-dimension check above proved
        // `height >= 1`. u64 headroom: stride and (height - 1) are each at
        // most u32::MAX (~4.29e9), so their product is at most ~1.8e19,
        // just under u64::MAX (~1.844e19) — no overflow. Adding width * 4
        // (at most ~1.7e10) still fits comfortably.
        let span = u64::from(stride)
            .checked_mul(u64::from(height - 1))
            .and_then(|rows| rows.checked_add(min_stride))
            .unwrap_or(u64::MAX);
        let expected = usize::try_from(span).unwrap_or(usize::MAX);

        if data.len() < expected {
            return Err(FrameError::DataTooShort { expected, actual: data.len() });
        }

        Ok(Self { data, width, height, stride })
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn stride(&self) -> u32 {
        self.stride
    }

    pub fn data(&self) -> &'a [u8] {
        self.data
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tight_accepts_exact_length() {
        let data = vec![0_u8; 8 * 4 * 3]; // 8x3, tightly packed BGRA
        let frame = BgraFrame::tight(8, 3, &data).unwrap();

        assert_eq!(frame.width(), 8);
        assert_eq!(frame.height(), 3);
        assert_eq!(frame.stride(), 32);
        assert_eq!(frame.data().len(), 96);
    }

    #[test]
    fn with_stride_accepts_padded_rows() {
        // width=8 -> 32 bytes/row minimum; stride=48 leaves 16 padding bytes
        // per row, and the buffer only needs to span through the last row's
        // pixel data, not its padding.
        let data = vec![0_u8; 48 * 2 + 32];
        let frame = BgraFrame::with_stride(8, 3, 48, &data).unwrap();

        assert_eq!(frame.stride(), 48);
        assert_eq!(frame.data().len(), 48 * 2 + 32);
    }

    #[test]
    fn with_stride_rejects_stride_less_than_width_times_four() {
        let data = vec![0_u8; 100];
        let result = BgraFrame::with_stride(8, 3, 31, &data);

        assert_eq!(result, Err(FrameError::StrideTooSmall { stride: 31, min: 32 }));
    }

    #[test]
    fn tight_rejects_data_too_short() {
        let data = vec![0_u8; 95]; // one byte short of 8x3x4=96
        let result = BgraFrame::tight(8, 3, &data);

        assert_eq!(result, Err(FrameError::DataTooShort { expected: 96, actual: 95 }));
    }

    #[test]
    fn with_stride_rejects_data_too_short() {
        // Needs to span 48*2 + 32 = 128 bytes; give it 127.
        let data = vec![0_u8; 127];
        let result = BgraFrame::with_stride(8, 3, 48, &data);

        assert_eq!(result, Err(FrameError::DataTooShort { expected: 128, actual: 127 }));
    }

    #[test]
    fn tight_rejects_zero_width() {
        let data: Vec<u8> = Vec::new();
        let result = BgraFrame::tight(0, 3, &data);

        assert_eq!(result, Err(FrameError::ZeroDimension { width: 0, height: 3 }));
    }

    #[test]
    fn tight_rejects_zero_height() {
        let data: Vec<u8> = Vec::new();
        let result = BgraFrame::tight(8, 0, &data);

        assert_eq!(result, Err(FrameError::ZeroDimension { width: 8, height: 0 }));
    }

    #[test]
    fn with_stride_single_row_needs_no_padding_span() {
        // height=1 means span = width*4 only; stride's padding never matters.
        let data = vec![0_u8; 32];
        let frame = BgraFrame::with_stride(8, 1, 1000, &data).unwrap();

        assert_eq!(frame.data().len(), 32);
    }
}
