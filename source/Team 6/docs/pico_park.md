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

The Rust game lives in `../src_code/pico_park/`. It now contains eight reference stages in the source order—First Steps, Key Bearer, Pressure, Throw Me, Elevator, The Long Drop, Split Paths, and Chain Gang—followed by the retained Blink Reversal stage. `src/levels.rs` preserves the source tile grids, object coordinates, switch links, moving-platform paths, and rope metadata. Runtime systems cover terrain/hazards, crates, pressure plates, levers, linked gates, moving platforms, one-way drop-through, teammate carry/throw, and a 44-pixel chain-rope constraint with the source's curved slack tether. Terrain, characters, keys, crates, switches, gates, moving platforms, doors, and backdrop are rasterized procedurally from the reference drawing rules; no image files are copied, and `THIRD_PARTY_NOTICES.md` records the MIT attribution. This is not frame-for-frame parity: Avian2D movement/collisions remain the existing motor, holding DOWN disables one-way colliders globally, keys use Avian2D physics instead of the source's per-tick simulation, linked gates open immediately, and the rope constraint is an approximate positional solver. Reference keys are picked up/dropped with the interact control and must be delivered to the exit. The reference puzzle stages are designed for at least two players, while the launcher still accepts `--players 1` through `--players 4`. `R` restarts, `N` advances after a clear, and `Escape` pauses or resumes. Keyboard controls are P1 `A`/`D` or arrows + `Space`/up, `S` drops through one-way platforms, and `E`/`F`/Shift grabs or throws; P2 uses `J`/`L`, `I`/`K`, and `U`/`H`/`O`; P3 uses `Z`/`C`, `X`/`V`, and `B`; P4 uses numpad `4`/`6`, `8`/`5`, and `7`. The in-game Keyboard (`K`) or BCI (`B`) mode menu remains responsive while gameplay is paused until selection.

The interface launcher registers only **Pico Park** and starts it without input-mode arguments, using the authenticated loopback TCP + version-1 MessagePack connection. The game ignores EEG snapshots and accepts only `task_action` messages with `task="pico-park"`, `status="emitted"`, finite timestamp, valid confidence, and one of `move_left`, `move_right`, or `jump`. `noop`, abstention, unrelated tasks, malformed/unknown actions, disconnection, and stale actions produce neutral controls. The HUD identifies connection, abstention, and task-action expiry, and explicitly reports neutral controls while waiting or disconnected. The interface currently has no configured task classifier or usable-signal-quality source, so no interpreted action is currently emitted; BCI controls therefore remain neutral unless a separately validated action pipeline is configured. No EEG features are recomputed or treated as game controls.

Blink Reversal maps each accepted, connected BCI `jump` task-action pulse to one gravity reversal. The mechanic remains locked in keyboard mode or when the interface disconnects. The pulse count is preserved even when multiple task actions arrive between game updates; pause consumes pending pulses, and restart, disconnection, and stage changes restore normal downward gravity. BCI movement pulses do not also jump in this stage; keyboard-controlled teammates can still jump away from either supporting surface. Contact grounding, variable-height jump assist, and recovery beyond either vertical world boundary follow the active gravity direction. This is game integration only: because no classifier/quality source is configured, the existing installation cannot emit the required blink action, and no live EEG or graphical playthrough has been validated.

This is not yet the complete design target. LAN hosting/client synchronization through Lightyear and `lightyear_avian2d` is not implemented. There is no hand-tracking provider, so it is not offered as a playable selection. Multi-headset control, audio, all-OS compatibility, and live hardware/performance behavior are unverified. Automated/headless checks are software-only; a graphical playthrough has not been performed. Build and use instructions are in `../src_code/pico_park/README.md` and the interface README.