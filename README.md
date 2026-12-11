# SiannLink (聲Link)

Decoupled, low-latency speech-to-speech translation system built in Rust.

- **`crates/proto`** (`siannlink-proto`): Shared wire protocol & binary audio frame codec.
- **`crates/node`** (`siannlink-node`): Thin edge audio client (mic/DSP/VAD/Opus/speaker).
- **`crates/hub`** (`siannlink-hub`): Pluggable translation & routing server (`Loopback`, `Cloud`, `Local` / `moonbox`, `Hybrid`).

See [ARCHITECTURE.md](./ARCHITECTURE.md) and [PROTOCOL.md](./PROTOCOL.md) for system design.

## Quickstart (NixOS)

```bash
git init
nix develop
```

Run the hub (Terminal 1):
```bash
cargo run -p siannlink-hub -- --config configs/loopback.toml
```

Run the node test client (Terminal 2):
```bash
cargo run -p siannlink-node -- --hub ws://127.0.0.1:8080/ws
```
