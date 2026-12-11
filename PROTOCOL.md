# SiannLink Wire Protocol (`siannlink-proto`)

Communication between **`siannlink-node`** (thin audio frontend) and **`siannlink-hub`** (translation & routing server) uses a single persistent **WebSocket** connection carrying:

1. **Text frames (JSON):** Session configuration, control signals, status updates, and metadata.
2. **Binary frames:** Low-overhead audio packets (20 ms Opus frames or raw PCM during testing).

---

## 1. Audio Format Defaults

| Parameter | Value | Notes |
| :--- | :--- | :--- |
| Sample Rate | `16000 Hz` | Optimal for speech recognition & Opus VoIP |
| Channels | `1` (Mono) | Voice capture / playback |
| Frame Duration | `20 ms` | 320 samples per frame |
| Codec | `Opus` (VoIP) | ~10× compression, low latency, packet-loss resilient |

---

## 2. Binary Frame Envelope

Every WebSocket binary message uses a compact **13-byte big-endian header** followed by raw audio bytes:

```text
 0                   1                   2                   3
 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1 2 3 4 5 6 7 8 9 0 1
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|   Type (1B)   |              Sequence (4B, u32) ...           |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|  ... Seq      |           Timestamp ms (8B, u64) ...          |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                     ... Timestamp ms                          |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
|                      Payload (N bytes)                        |
+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+-+
```

- `Type = 0x01`: `AUDIO_IN` (Node → Hub, Opus frame)
- `Type = 0x02`: `AUDIO_OUT` (Hub → Node, Opus frame)
- `Type = 0x11`: `PCM_IN` (Node → Hub, raw 16-bit PCM for debug/loopback)
- `Type = 0x12`: `PCM_OUT` (Hub → Node, raw 16-bit PCM for debug/loopback)

---

## 3. JSON Control & Status Messages

### Node → Hub (`NodeMessage`)
- `start_session`: `{ "type": "start_session", "config": { "src_lang": "en", "dst_lang": "vi", "register": "casual", "voice_id": null } }`
- `control`: `{ "type": "control", "event": "barge_in" | "stop" | "end_turn" }`
- `ping`: `{ "type": "ping", "ts_ms": 1700000000000 }`

### Hub → Node (`HubMessage`)
- `session_ready`: `{ "type": "session_ready", "session_id": "...", "mode": "loopback" | "cloud" | "local" }`
- `status`: `{ "type": "status", "state": "idle" | "listening" | "thinking" | "speaking" }`
- `transcript`: `{ "type": "transcript", "src_text": "...", "dst_text": "..." }`
- `error`: `{ "type": "error", "message": "..." }`
- `pong`: `{ "type": "pong", "ts_ms": 1700000000000 }`
