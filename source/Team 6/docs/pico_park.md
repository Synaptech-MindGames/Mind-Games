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

The Rust game lives in `../src_code/pico_park/`. It provides local one-to-four-player 2D co-op using Bevy 0.20.1, Avian2D 0.8, and Leafwing Input Manager 0.22. Four data-driven stages in `src/levels.rs` cover introductory traversal, a high key ledge that encourages player stacking, a spike hazard, and Blink Reversal, a gravity-flipping ceiling route. Every active player must collect the key and reach the exit; falling or touching spikes respawns that player at the current stage's spawn. `R` restarts the current stage, `N` advances after a clear and loops after the last stage, and `Escape` pauses or resumes. The fixed-step movement motor includes acceleration, a speed cap, ground/air friction, buffered and coyote-time jumps, variable jump height, and Avian contact-based grounding. Original pixel-art sprites and a starfield are generated from `src/visuals.rs`; there are no bundled third-party art assets. Team-colored characters show facing/jump feedback, keys float, and the exit reflects its lock state. The responsive HUD and menus show level/objective and BCI-neutral status; the orthographic camera keeps a minimum world view at changing aspect ratios. On launch, an in-game menu lets players choose Keyboard (`K`) or BCI controls (`B`); the simulation stays paused until a choice is made, while the menu remains responsive. Keyboard controls are P1 `A`/`D` + `Space`, P2 arrows + `Right Shift`, P3 `J`/`L` + `I`, and P4 numpad `4`/`6` + `8`. The game connects to the interface only when BCI controls are selected; keyboard mode stays local.

The interface launcher registers only **Pico Park** and starts it without input-mode arguments, using the authenticated loopback TCP + version-1 MessagePack connection. The game ignores EEG snapshots and accepts only `task_action` messages with `task="pico-park"`, `status="emitted"`, finite timestamp, valid confidence, and one of `move_left`, `move_right`, or `jump`. `noop`, abstention, unrelated tasks, malformed/unknown actions, disconnection, and stale actions produce neutral controls. The HUD identifies connection, abstention, and task-action expiry, and explicitly reports neutral controls while waiting or disconnected. The interface currently has no configured task classifier or usable-signal-quality source, so no interpreted action is currently emitted; BCI controls therefore remain neutral unless a separately validated action pipeline is configured. No EEG features are recomputed or treated as game controls.

Blink Reversal maps each accepted, connected BCI `jump` task-action pulse to one gravity reversal. The mechanic remains locked in keyboard mode or when the interface disconnects. The pulse count is preserved even when multiple task actions arrive between game updates; pause consumes pending pulses, and restart, disconnection, and stage changes restore normal downward gravity. BCI movement pulses do not also jump in this stage; keyboard-controlled teammates can still jump away from either supporting surface. Contact grounding, variable-height jump assist, and recovery beyond either vertical world boundary follow the active gravity direction. This is game integration only: because no classifier/quality source is configured, the existing installation cannot emit the required blink action, and no live EEG or graphical playthrough has been validated.

This is not yet the complete design target. LAN hosting/client synchronization through Lightyear and `lightyear_avian2d` is not implemented. There is no hand-tracking provider, so it is not offered as a playable selection. Multi-headset control, audio, all-OS compatibility, and live hardware/performance behavior are unverified. Keyboard local co-op and the headless authenticated protocol smoke test are software-only checks. Build and use instructions are in `../src_code/pico_park/README.md` and the interface README.