# Game plan

Pico park!!

The interface owns headset connection management, data acquisition, multi-headset management, and reconnection through BrainFlow as an embedded, replaceable hardware backend. LSL is optional for external or network EEG streams, and interface-to-game communication uses TCP + MessagePack.

Also we need to figure out the game engine
There will be three modes, BCI mode, WASD/space mode, and hand tracking mode

The target is up to 4 headsets connected to one device; compatibility and performance require hardware validation. The game is intended to support LAN play.

So

## Libraries

Language - Rust
Engine - Bevy 0.20.1
2D physics - Avian2D 0.8	
LAN multiplayer - Lightyear 0.31	
Networked physics - lightyear_avian2d 0.31	
Input management - Leafwing Input Manager 0.22	
Interface-to-game communication - TCP + MessagePack (rmp-serde)
Serialization - Serde	
Game UI - Bevy UI	
Audio - Bevy Audio	
Testing - cargo test + Proptest

## Goals

1. Prefer wireless USB dongles over the Wi-Fi Shield. Use LSL only for optional external or network EEG streams.

2. Investigate open source recreations of Pico park, and if none exist, gotta get to creating one.
    I am completely down for making everything in Rust (Helps AI catch bugs and create programs that actually run) and specifically choosing libraries in Rust that will help to minimize ai slop.

3. Confirm it'll work on all OS's.

5. Will connect through LAN hosting (Local Area Network hosting), specifically direct client-server networking over a private IPv4 network

6. 2D game. Use github.com/Vanndavid/picopark-online as a reference when recreating in rust + bevy

7. Request data samples
    1. Clench left hand and hold. plus sporadic hand clenches
    2. Clench right hand and hold plus sporadic hand clenches
    3. Blink for jump

## Implemented playable slice

The Rust game lives in `../src_code/pico_park/`. It provides a local two-to-four-player 2D platform course using Bevy 0.20.1, Avian2D 0.8, and Leafwing Input Manager 0.22. Players collect a key, then all active players must reach the exit. Falling players respawn; `R` restarts the level. Standalone keyboard mode uses P1 `A`/`D` + `Space`, P2 arrows + `Right Shift`, P3 `J`/`L` + `I`, and P4 numpad `4`/`6` + `8`.

The interface launcher registers **Pico Park (BCI mode)** and starts it with the authenticated loopback TCP + version-1 MessagePack connection. The game ignores EEG snapshots and accepts only `task_action` messages with `task="pico-park"`, `status="emitted"`, finite timestamp, valid confidence, and one of `move_left`, `move_right`, or `jump`. `noop`, abstention, unrelated tasks, malformed/unknown actions, disconnection, and stale actions produce neutral controls. The interface currently has no configured task classifier or usable-signal-quality source, so no interpreted action is currently emitted; BCI mode therefore remains neutral unless a separately validated action pipeline is configured. No EEG features are recomputed or treated as game controls.

This is not yet the complete design target. LAN hosting/client synchronization through Lightyear and `lightyear_avian2d` is not implemented. There is no hand-tracking provider; selecting `--mode hand-tracking` deliberately leaves player 1 neutral. Multi-headset control, audio, all-OS compatibility, and live hardware/performance behavior are unverified. Keyboard local co-op and the headless authenticated protocol smoke test are software-only checks. Build and use instructions are in `../src_code/pico_park/README.md` and the interface README.