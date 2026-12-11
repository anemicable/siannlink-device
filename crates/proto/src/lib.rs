use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Default speech audio parameters shared across Node and Hub.
pub const SAMPLE_RATE_HZ: u32 = 16_000;
pub const CHANNELS: u16 = 1;
pub const FRAME_DURATION_MS: u32 = 20;
pub const SAMPLES_PER_FRAME: usize = (SAMPLE_RATE_HZ as usize * FRAME_DURATION_MS as usize) / 1000;

/// Fixed binary header size: 1B type + 4B seq + 8B timestamp_ms.
pub const BINARY_HEADER_LEN: usize = 13;

#[derive(Debug, Error)]
pub enum FrameError {
    #[error("binary frame too short: expected at least {BINARY_HEADER_LEN} bytes, got {0}")]
    TooShort(usize),
    #[error("unknown audio frame type tag: 0x{0:02x}")]
    UnknownKind(u8),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioFrameKind {
    AudioIn = 0x01,
    AudioOut = 0x02,
    PcmIn = 0x11,
    PcmOut = 0x12,
}

impl TryFrom<u8> for AudioFrameKind {
    type Error = FrameError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x01 => Ok(Self::AudioIn),
            0x02 => Ok(Self::AudioOut),
            0x11 => Ok(Self::PcmIn),
            0x12 => Ok(Self::PcmOut),
            other => Err(FrameError::UnknownKind(other)),
        }
    }
}

/// Compact binary audio frame transmitted over WebSocket binary messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioFrame {
    pub kind: AudioFrameKind,
    pub seq: u32,
    pub ts_ms: u64,
    pub payload: Vec<u8>,
}

impl AudioFrame {
    pub fn encode(&self) -> Vec<u8> {
        let mut buf = Vec::with_capacity(BINARY_HEADER_LEN + self.payload.len());
        buf.push(self.kind as u8);
        buf.extend_from_slice(&self.seq.to_be_bytes());
        buf.extend_from_slice(&self.ts_ms.to_be_bytes());
        buf.extend_from_slice(&self.payload);
        buf
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, FrameError> {
        if bytes.len() < BINARY_HEADER_LEN {
            return Err(FrameError::TooShort(bytes.len()));
        }

        let kind = AudioFrameKind::try_from(bytes[0])?;
        let seq = u32::from_be_bytes([bytes[1], bytes[2], bytes[3], bytes[4]]);
        let ts_ms = u64::from_be_bytes([
            bytes[5], bytes[6], bytes[7], bytes[8], bytes[9], bytes[10], bytes[11], bytes[12],
        ]);
        let payload = bytes[BINARY_HEADER_LEN..].to_vec();

        Ok(Self {
            kind,
            seq,
            ts_ms,
            payload,
        })
    }
}

/// Cultural/politeness register used to steer natural translation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Register {
    Casual,
    Polite,
    Formal,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionConfig {
    pub src_lang: String,
    pub dst_lang: String,
    pub register: Register,
    pub voice_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlEvent {
    BargeIn,
    Stop,
    EndTurn,
}

/// JSON messages sent from Node -> Hub.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeMessage {
    StartSession { config: SessionConfig },
    Control { event: ControlEvent },
    Ping { ts_ms: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendMode {
    Loopback,
    Cloud,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HubState {
    Idle,
    Listening,
    Thinking,
    Speaking,
}

/// JSON messages sent from Hub -> Node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum HubMessage {
    SessionReady {
        session_id: String,
        mode: BackendMode,
    },
    Status {
        state: HubState,
    },
    Transcript {
        src_text: String,
        dst_text: String,
    },
    Error {
        message: String,
    },
    Pong {
        ts_ms: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn audio_frame_roundtrip() {
        let frame = AudioFrame {
            kind: AudioFrameKind::AudioIn,
            seq: 42,
            ts_ms: 1_700_000_000_123,
            payload: vec![1, 2, 3, 4, 5],
        };
        let encoded = frame.encode();
        let decoded = AudioFrame::decode(&encoded).expect("valid frame");
        assert_eq!(frame, decoded);
    }
}
