pub mod loopback;

use anyhow::Result;
use async_trait::async_trait;
use siannlink_proto::{AudioFrame, BackendMode, SessionConfig};

/// Pluggable translation engine interface implemented by Loopback, Cloud, and Local providers.
#[async_trait]
pub trait TranslationProvider: Send + Sync {
    fn mode(&self) -> BackendMode;

    async fn on_session_start(&mut self, config: &SessionConfig) -> Result<()>;

    /// Processes an incoming audio frame from a Node and returns zero or more output audio frames.
    async fn on_audio_frame(&mut self, frame: AudioFrame) -> Result<Vec<AudioFrame>>;

    /// Cancels any in-flight generation/audio when the user interrupts (barge-in).
    async fn on_barge_in(&mut self) -> Result<()>;
}
