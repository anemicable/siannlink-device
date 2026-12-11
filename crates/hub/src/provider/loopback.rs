use anyhow::Result;
use async_trait::async_trait;
use siannlink_proto::{AudioFrame, AudioFrameKind, BackendMode, SessionConfig};
use tracing::info;

use super::TranslationProvider;

/// Zero-AI echo provider for verifying Node <-> Hub framing and measuring transport latency.
#[derive(Default)]
pub struct LoopbackProvider;

#[async_trait]
impl TranslationProvider for LoopbackProvider {
    fn mode(&self) -> BackendMode {
        BackendMode::Loopback
    }

    async fn on_session_start(&mut self, config: &SessionConfig) -> Result<()> {
        info!(
            src = %config.src_lang,
            dst = %config.dst_lang,
            register = ?config.register,
            "loopback session started"
        );
        Ok(())
    }

    async fn on_audio_frame(&mut self, mut frame: AudioFrame) -> Result<Vec<AudioFrame>> {
        frame.kind = match frame.kind {
            AudioFrameKind::AudioIn => AudioFrameKind::AudioOut,
            AudioFrameKind::PcmIn => AudioFrameKind::PcmOut,
            other => other,
        };
        Ok(vec![frame])
    }

    async fn on_barge_in(&mut self) -> Result<()> {
        info!("loopback barge-in received");
        Ok(())
    }
}
