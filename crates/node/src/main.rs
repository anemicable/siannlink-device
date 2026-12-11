use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Result;
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use siannlink_proto::{
    AudioFrame, AudioFrameKind, HubMessage, NodeMessage, Register, SessionConfig,
    SAMPLES_PER_FRAME,
};
use tokio_tungstenite::tungstenite::Message;
use tracing::{info, warn};

#[derive(Debug, Parser)]
#[command(name = "siannlink-node", about = "SiannLink thin audio edge client")]
struct Args {
    #[arg(long, default_value = "ws://127.0.0.1:8080")]
    hub: String,

    #[arg(long, default_value = "en")]
    src_lang: String,

    #[arg(long, default_value = "vi")]
    dst_lang: String,

    /// Number of synthetic 20ms PCM frames to send in Phase 0 loopback smoke test.
    #[arg(long, default_value_t = 5)]
    test_frames: u32,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let args = Args::parse();
    info!(hub = %args.hub, "connecting to siannlink-hub");

    let (mut ws, _) = tokio_tungstenite::connect_async(&args.hub).await?;

    let start = NodeMessage::StartSession {
        config: SessionConfig {
            src_lang: args.src_lang,
            dst_lang: args.dst_lang,
            register: Register::Casual,
            voice_id: None,
        },
    };
    ws.send(Message::Text(serde_json::to_string(&start)?))
        .await?;

    // Wait for SessionReady before streaming audio frames.
    while let Some(msg) = ws.next().await {
        match msg? {
            Message::Text(text) => {
                let parsed: HubMessage = serde_json::from_str(&text)?;
                info!(?parsed, "hub message");
                if matches!(parsed, HubMessage::SessionReady { .. }) {
                    break;
                }
            }
            other => warn!(?other, "unexpected pre-session message"),
        }
    }

    // Phase 0 smoke test: stream synthetic 20ms PCM frames (320 * i16 = 640 bytes)
    // and measure round-trip wire latency.
    // Phase 1 will replace this loop with real mic capture (cpal) + VAD + Opus encode/decode.
    let silent_pcm = vec![0u8; SAMPLES_PER_FRAME * 2];

    for seq in 0..args.test_frames {
        let sent_ts = now_ms();
        let frame = AudioFrame {
            kind: AudioFrameKind::PcmIn,
            seq,
            ts_ms: sent_ts,
            payload: silent_pcm.clone(),
        };
        ws.send(Message::Binary(frame.encode())).await?;

        // Read until we get the echoed binary frame back.
        while let Some(msg) = ws.next().await {
            match msg? {
                Message::Binary(bytes) => {
                    let reply = AudioFrame::decode(&bytes)?;
                    let rtt_ms = now_ms().saturating_sub(reply.ts_ms);
                    info!(
                        seq = reply.seq,
                        kind = ?reply.kind,
                        bytes = reply.payload.len(),
                        rtt_ms,
                        "received audio frame"
                    );
                    break;
                }
                Message::Text(text) => {
                    let parsed: HubMessage = serde_json::from_str(&text)?;
                    info!(?parsed, "hub status");
                }
                _ => {}
            }
        }

        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    ws.close(None).await?;
    info!("smoke test complete");
    Ok(())
}
