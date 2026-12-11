mod config;
mod provider;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{bail, Result};
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use siannlink_proto::{AudioFrame, BackendMode, ControlEvent, HubMessage, HubState, NodeMessage};
use tokio::net::{TcpListener, TcpStream};
use tokio_tungstenite::tungstenite::Message;
use tracing::{error, info, warn};

use crate::config::HubConfig;
use crate::provider::loopback::LoopbackProvider;
use crate::provider::TranslationProvider;

static NEXT_SESSION_ID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Parser)]
#[command(name = "siannlink-hub", about = "SiannLink translation & routing hub")]
struct Args {
    #[arg(long, default_value = "configs/loopback.toml")]
    config: PathBuf,
}

fn build_provider(cfg: &HubConfig) -> Result<Box<dyn TranslationProvider>> {
    match cfg.mode {
        BackendMode::Loopback => Ok(Box::new(LoopbackProvider)),
        BackendMode::Cloud => {
            bail!("cloud provider not wired up yet (Phase 1 next step) — use configs/loopback.toml for now")
        }
        BackendMode::Local => {
            bail!("local provider not wired up yet (Phase 2) — use configs/loopback.toml for now")
        }
    }
}

async fn send_json<S>(ws: &mut S, msg: &HubMessage) -> Result<()>
where
    S: SinkExt<Message, Error = tokio_tungstenite::tungstenite::Error> + Unpin,
{
    let text = serde_json::to_string(msg)?;
    ws.send(Message::Text(text)).await?;
    Ok(())
}

async fn handle_connection(stream: TcpStream, cfg: HubConfig) -> Result<()> {
    let peer = stream.peer_addr()?;
    let mut ws = tokio_tungstenite::accept_async(stream).await?;
    let mut provider = build_provider(&cfg)?;
    let session_id = format!("sess-{}", NEXT_SESSION_ID.fetch_add(1, Ordering::Relaxed));

    info!(%peer, %session_id, mode = ?provider.mode(), "node connected");

    while let Some(incoming) = ws.next().await {
        let msg = match incoming {
            Ok(m) => m,
            Err(err) => {
                warn!(%peer, %err, "websocket read error");
                break;
            }
        };

        match msg {
            Message::Text(text) => match serde_json::from_str::<NodeMessage>(&text) {
                Ok(NodeMessage::StartSession { config }) => {
                    provider.on_session_start(&config).await?;
                    send_json(
                        &mut ws,
                        &HubMessage::SessionReady {
                            session_id: session_id.clone(),
                            mode: provider.mode(),
                        },
                    )
                    .await?;
                    send_json(
                        &mut ws,
                        &HubMessage::Status {
                            state: HubState::Listening,
                        },
                    )
                    .await?;
                }
                Ok(NodeMessage::Control { event }) => match event {
                    ControlEvent::BargeIn => {
                        provider.on_barge_in().await?;
                        send_json(
                            &mut ws,
                            &HubMessage::Status {
                                state: HubState::Listening,
                            },
                        )
                        .await?;
                    }
                    ControlEvent::EndTurn => {
                        send_json(
                            &mut ws,
                            &HubMessage::Status {
                                state: HubState::Thinking,
                            },
                        )
                        .await?;
                    }
                    ControlEvent::Stop => {
                        send_json(
                            &mut ws,
                            &HubMessage::Status {
                                state: HubState::Idle,
                            },
                        )
                        .await?;
                    }
                },
                Ok(NodeMessage::Ping { ts_ms }) => {
                    send_json(&mut ws, &HubMessage::Pong { ts_ms }).await?;
                }
                Err(err) => {
                    send_json(
                        &mut ws,
                        &HubMessage::Error {
                            message: format!("invalid JSON message: {err}"),
                        },
                    )
                    .await?;
                }
            },
            Message::Binary(bytes) => match AudioFrame::decode(&bytes) {
                Ok(frame) => {
                    let out_frames = provider.on_audio_frame(frame).await?;
                    for out in out_frames {
                        ws.send(Message::Binary(out.encode())).await?;
                    }
                }
                Err(err) => {
                    send_json(
                        &mut ws,
                        &HubMessage::Error {
                            message: format!("invalid audio frame: {err}"),
                        },
                    )
                    .await?;
                }
            },
            Message::Close(_) => break,
            Message::Ping(_) | Message::Pong(_) | Message::Frame(_) => {}
        }
    }

    info!(%peer, %session_id, "node disconnected");
    Ok(())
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
    let cfg = HubConfig::load(&args.config)?;

    // Validate provider availability at startup so misconfigurations fail fast.
    let _ = build_provider(&cfg)?;

    let listener = TcpListener::bind(&cfg.bind_addr).await?;
    info!(addr = %cfg.bind_addr, mode = ?cfg.mode, "siannlink-hub listening");

    loop {
        let (stream, _) = listener.accept().await?;
        let conn_cfg = cfg.clone();
        tokio::spawn(async move {
            if let Err(err) = handle_connection(stream, conn_cfg).await {
                error!(%err, "connection error");
            }
        });
    }
}
