use serde::Serialize;
use serde_json::Value;
use std::io::{self, Write};

pub const PROTOCOL_VERSION: u64 = 1;
pub const MAX_FRAME_BYTES: usize = 1_048_576;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProtocolError {
    EmptyFrame,
    FrameTooLarge,
    InvalidMessage,
    UnsupportedVersion,
}

impl std::fmt::Display for ProtocolError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::EmptyFrame => "empty MessagePack frame",
            Self::FrameTooLarge => "MessagePack frame exceeds the 1 MiB limit",
            Self::InvalidMessage => "invalid MessagePack game message",
            Self::UnsupportedVersion => "unsupported game protocol version",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for ProtocolError {}

pub fn encode_frame<T: Serialize>(message: &T) -> Result<Vec<u8>, ProtocolError> {
    let payload = rmp_serde::to_vec_named(message).map_err(|_| ProtocolError::InvalidMessage)?;
    if payload.is_empty() {
        return Err(ProtocolError::EmptyFrame);
    }
    if payload.len() > MAX_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge);
    }
    let mut frame = Vec::with_capacity(4 + payload.len());
    frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    frame.extend_from_slice(&payload);
    Ok(frame)
}

pub fn write_frame<T: Serialize>(writer: &mut impl Write, message: &T) -> io::Result<()> {
    let frame = encode_frame(message).map_err(io::Error::other)?;
    writer.write_all(&frame)
}

#[derive(Debug, Default)]
pub struct FrameDecoder {
    buffer: Vec<u8>,
}

impl FrameDecoder {
    pub fn feed(&mut self, input: &[u8]) -> Result<Vec<Value>, ProtocolError> {
        self.buffer.extend_from_slice(input);
        let mut messages = Vec::new();

        loop {
            if self.buffer.len() < 4 {
                break;
            }
            let length =
                u32::from_be_bytes(self.buffer[..4].try_into().expect("four bytes")) as usize;
            if length == 0 {
                self.buffer.clear();
                return Err(ProtocolError::EmptyFrame);
            }
            if length > MAX_FRAME_BYTES {
                self.buffer.clear();
                return Err(ProtocolError::FrameTooLarge);
            }
            if self.buffer.len() < 4 + length {
                break;
            }

            let payload = self.buffer[4..4 + length].to_vec();
            self.buffer.drain(..4 + length);
            let message: Value =
                rmp_serde::from_slice(&payload).map_err(|_| ProtocolError::InvalidMessage)?;
            if message.get("version").and_then(Value::as_u64) != Some(PROTOCOL_VERSION) {
                return Err(ProtocolError::UnsupportedVersion);
            }
            if !message.is_object() {
                return Err(ProtocolError::InvalidMessage);
            }
            messages.push(message);
        }
        Ok(messages)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn decoder_handles_partial_and_coalesced_frames() {
        let first = encode_frame(&json!({"version": 1, "type": "connected"})).unwrap();
        let second = encode_frame(&json!({"version": 1, "type": "status"})).unwrap();
        let mut decoder = FrameDecoder::default();

        assert!(decoder.feed(&first[..2]).unwrap().is_empty());
        let mut coalesced = first[2..].to_vec();
        coalesced.extend_from_slice(&second);
        let messages = decoder.feed(&coalesced).unwrap();

        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0]["type"], "connected");
        assert_eq!(messages[1]["type"], "status");
    }

    #[test]
    fn decoder_rejects_invalid_lengths_and_versions() {
        let mut decoder = FrameDecoder::default();
        assert_eq!(decoder.feed(&[0, 0, 0, 0]), Err(ProtocolError::EmptyFrame));
        let too_large = ((MAX_FRAME_BYTES + 1) as u32).to_be_bytes();
        assert_eq!(decoder.feed(&too_large), Err(ProtocolError::FrameTooLarge));

        let unsupported = encode_frame(&json!({"version": 2, "type": "connected"})).unwrap();
        assert_eq!(
            decoder.feed(&unsupported),
            Err(ProtocolError::UnsupportedVersion)
        );
    }

    #[test]
    fn decoder_rejects_malformed_payloads() {
        let mut frame = Vec::from(1_u32.to_be_bytes());
        frame.push(0xc1);
        assert_eq!(
            FrameDecoder::default().feed(&frame),
            Err(ProtocolError::InvalidMessage)
        );
    }
}
