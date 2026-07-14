//! Platform-neutral texture-send interface implemented by each backend.

use crate::error::SendError;
use crate::frame::BgraFrame;

pub trait TextureSender {
    fn send_frame(&mut self, frame: &BgraFrame<'_>) -> Result<(), SendError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    struct RecordingSender {
        sent: Vec<(u32, u32)>,
    }

    impl TextureSender for RecordingSender {
        fn send_frame(&mut self, frame: &BgraFrame<'_>) -> Result<(), SendError> {
            self.sent.push((frame.width(), frame.height()));

            Ok(())
        }
    }

    #[test]
    fn dyn_texture_sender_records_sent_frame() {
        let data = vec![0_u8; 4];
        let frame = BgraFrame::tight(1, 1, &data).unwrap();
        let mut recording = RecordingSender { sent: Vec::new() };
        // Object-safety proof, mirroring gemelli's RecordingPublisher.
        let sender: &mut dyn TextureSender = &mut recording;

        sender.send_frame(&frame).unwrap();

        assert_eq!(recording.sent, vec![(1, 1)]);
    }
}
