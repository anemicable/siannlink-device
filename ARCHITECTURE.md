# SiannLink (聲Link) — System Architecture & Design Notes

> Living design document capturing the system architecture, engineering constraints, and roadmap for a decoupled, low-latency speech-to-speech translation device.

---

## 1. Vision & Core Goals

Build a personal real-time speech-to-speech translation system that:
- Converts spoken input into **natural, culturally aware native speech** (idioms, register/formality, conversational context — not literal word-for-word translation).
- Speaks in the **user's own voice pattern** (voice cloning / voice replication).
- **Decouples I/O from compute**: a sleek, ultra-light neck wearable (inspired by *Ghost in the Shell*) acts as a thin audio frontend, while compute lives off-neck.
- Supports **two interchangeable backend modes**:
  1. **Cloud Mode:** Leverages cloud compute for lowest latency, highest cultural nuance, voice cloning, and advanced features (e.g., tonal fidelity, multimodal/vision extensions).
  2. **Local Mode:** Runs on a local server (Home Mini-Cloud over VPN/LAN) or companion smartphone/SBC for privacy, zero API cost, and offline resilience.

---

## 2. Decoupled 3-Tier Architecture

```text
[1. Thin Frontend]    ──(BLE / Wi-Fi)──▶  [2. Companion Hub / Router]  ──(5G / Wi-Fi)──▶  [3. Heavy Backend]
Neckband / BT Headset                      Smartphone or Linux SBC                         Cloud APIs or Home Mini-Cloud
(Zero AI compute)                          (Routing + Offline Fallback)                    (Maximum quality & speed)
```

### Tier 1 — Thin Audio Frontend (Neck Wearable / Headset)
- **Hardware (eventual):** Low-power MCU (e.g., ESP32-S3 or nRF5340), directional mic array + optional **bone-conduction / throat vibration pickup (VPU)** for physical voice isolation, directional neck speakers or paired earbuds, tactile push-to-talk / cancel button, subtle LED/haptic feedback.
- **Hardware (Phase 1 dev):** Standard Bluetooth headset or USB mic + headphones connected to a Linux dev machine.
- **Responsibility:** Pure audio I/O + minimal DSP/compression. Knows nothing about AI models.

### Tier 2 — Companion Hub / Mode Router
- **Options:**
  - **Smartphone:** Strong modern NPU, 5G modem, battery, BLE/Wi-Fi already in pocket.
  - **Dedicated Linux Pocket Box:** Raspberry Pi 5 (8GB) or NVIDIA Jetson Orin Nano running headless Linux.
- **Responsibility:**
  - Maintains persistent streaming connection to Tier 3 (`Cloud Mode`).
  - Monitors network health/latency and falls back to `Local Mode` when offline or degraded.
  - Holds session state (active language pair, formality/register, rolling conversation context).

### Tier 3 — Pluggable Translation Backends
1. **Cloud Mode:**
   - Either **chained cloud pipeline**: `Opus → STT → Cultural LLM → Voice-Cloned TTS → Opus stream back`
   - Or **native Speech-to-Speech multimodal model** (e.g., Gemini Live / Live Translate) for lowest latency and prosody preservation.
   - Voice-cloned TTS runs in the cloud (not on-device) to minimize local compute and maximize quality.
2. **Local Mode (Smartphone / Local Mini-PC / Home Mini-Cloud):**
   - **Home Mini-Cloud option:** A mini-PC/desktop with a GPU at home, reachable over WireGuard/Tailscale for private, $0/min inference.
   - **Fully offline edge pipeline:** `whisper.cpp` (STT) → quantized small LLM (`llama.cpp`, 1B–4B) → local custom-trained TTS (`Piper` / VITS checkpoint fine-tuned once on the user's voice, ~60 MB) for fast local voice replication without heavy zero-shot cloning.

---

## 3. Shared Frontend ↔ Backend Protocol

A single streaming contract decouples the frontend from whichever backend is active:

```text
Frontend (Neck / Headset)                 Backend (Cloud Mode OR Local Mode)
─────────────────────────                 ──────────────────────────────────
1. START_SESSION { src, dst, tone, voice_id } ──▶ Configures context & voice
2. AUDIO_IN (Opus, 20ms frames)               ──▶ Streams user speech
3. CONTROL { BARGE_IN | STOP | MODE_SWITCH }  ──▶ Interrupts / updates state
                                              ◀── 4. STATUS { LISTENING | THINKING | SPEAKING | MODE }
                                              ◀── 5. AUDIO_OUT (Opus, 20ms frames)
                                              ◀── 6. META (optional transcripts / latency metrics)
```

---

## 4. End-to-End Pipeline & Missing-Link Components

```text
[Mic / VPU] → [AEC + Noise Suppression + VAD/Endpointing] → [Opus Encode]
                                                                 │
                     ┌───────────────────────────────────────────┴───────────────────────────────────────────┐
                     ▼ (Cloud Mode: WebSocket / WebRTC)                                                      ▼ (Local Mode)
       [Cloud: STT + Context LLM + Voice-Cloned TTS]                                        [whisper.cpp + llama.cpp + Custom Piper]
                     │                                                                                       │
                     └───────────────────────────────────────────┬───────────────────────────────────────────┘
                                                                 ▼
                                     [Jitter Buffer + Opus Decode + Barge-in State Machine] → [Speaker / Earbuds]
```

Key subsystems required beyond basic STT/LLM/TTS:
1. **Audio Front-End DSP:**
   - Raw PCM capture (16 kHz, 16-bit mono).
   - **Acoustic Echo Cancellation (AEC):** Prevents the mic from re-capturing translated playback and looping.
   - **Noise Suppression** (e.g., RNNoise / DeepFilterNet) + optional beamforming / throat VPU.
   - **VAD & Endpointing:** Distinguishes natural breathing pauses from end-of-turn.
   - **Speaker ID / Diarization (future):** Distinguishes user vs. interlocutor for automatic bidirectional routing.
2. **Codec & Transport:**
   - **Opus** (20 ms frames) for ~10× bandwidth reduction with minimal latency.
   - Persistent **WebSocket or WebRTC** connection (avoid per-utterance HTTP handshakes).
   - **Jitter buffer** on playback to prevent choppy audio on unstable networks.
3. **Conversation State & Cultural Context:**
   - Rolling conversation memory (pronoun/reference resolution across turns).
   - Configurable register/formality (`casual`, `polite`, `formal`) and persistent `voice_id`.
4. **State Machine & UX:**
   - States: `IDLE → LISTENING → STREAMING → SPEAKING`.
   - **Barge-in:** Immediately cancels playback and flushes audio buffers when the user interrupts.
   - Subtle LED/haptic/chime cues for mode (`CLOUD` vs `LOCAL`) and listening state.
5. **Security & Power:**
   - TLS/DTLS encryption (voice audio and voiceprint are sensitive biometric data).
   - Idle sleep for CPU/radio, waking on button press or low-power VAD.

---

## 5. OS, Compute & Language Strategy

- **Where latency actually lives:** OS/kernel audio I/O is ~5–20 ms; AI + network is ~300–3,000 ms. Focus optimization on **chunked streaming** and native audio/inference engines rather than exotic OSes.
- **Dev Machine (NixOS):** Works well. Use a `flake.nix` devShell; enable `programs.nix-ld` if prototyping with Python ML wheels, or keep core components in Rust/C++.
- **Target Edge Linux (if using an SBC):**
  - *Hardware bring-up / GPIO / HATs:* **Raspberry Pi OS Lite (64-bit, headless)** or minimal Debian (~150–200 MB RAM idle, best driver/firmware support).
  - *Reproducible appliance (USB/standard BT):* **Minimal headless NixOS (`aarch64-linux`)**, cross-built from x86_64.
- **Core Daemon Language:** **Rust** or **C++** for low-latency audio loops, ring buffers, Opus, WebSocket, and state machine (Python acceptable only for throwaway v0 experiments).
- **Audio Layer:** Raw **ALSA** (dedicated wired/I2S hardware, lowest latency) or **PipeWire** (Bluetooth headsets + `module-echo-cancel`).

---

## 6. Known Constraints & Future Quality Goals

- **Tonal Languages (SEA — Thai, Vietnamese, Lao, etc.):** Pitch contour changes lexical meaning. Cross-lingual voice cloning must accurately preserve target-language tones rather than flattening them to the speaker's native prosody. *(Deferred for v0; critical benchmark when selecting production TTS/S2S models.)*
- **Latency Target:** Sub-second (<800 ms) time-to-first-audio in Cloud Mode via chunked streaming; ~1.5–3 s acceptable fallback in Local Mode.
- **Bluetooth HFP/HSP Quirk on Linux:** Bidirectional BT audio (simultaneous mic + speaker) requires careful PipeWire/WirePlumber/BlueZ codec configuration (mSBC/LC3).

---

## 7. Phased Roadmap

- **Phase 0 — Foundation (Current):** Initialize git repo, lock down architecture notes and Frontend↔Backend protocol schema.
- **Phase 1 — Cloud Mode v0 Prototype:** Run on Linux dev machine using a standard mic/Bluetooth headset as the simulated frontend. Stream Opus audio to a Cloud backend and play back translated speech with low latency and barge-in.
- **Phase 2 — Local Mode & Companion Hub:** Add `LocalBackend` (Home Mini-Cloud or smartphone/SBC) behind the same protocol with automatic failover.
- **Phase 3 — Custom Neck Frontend:** Build lightweight wearable hardware (ESP32-S3 / VPU mic / directional audio) speaking the exact same protocol.
