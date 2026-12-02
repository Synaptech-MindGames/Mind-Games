# Mind-Games Pico Park

A local Rust/Bevy co-op platformer using Bevy 0.20.1, Avian2D 0.8, and Leafwing Input Manager 0.22.

## Reference port

`src/levels.rs` contains the eight authored Pico Park Online stages in source order: First Steps, Key Bearer, Pressure, Throw Me, Elevator, The Long Drop, Split Paths, and Chain Gang. Their tile grids, spawn/key/door locations, switch wiring, one-way surfaces, moving-platform paths, and rope metadata are represented in Rust. The original Blink Reversal stage remains as a ninth stage.

The runtime implements source-level terrain and hazards, crates, keys and exits, pressure plates, levers, linked gates, moving platforms, one-way drop-through, teammate carry/throw, and a 44-pixel chain-rope constraint with the reference's curved slack tether. Terrain, characters, keys, crates, switches, gates, platforms, doors, and backdrop are rasterized procedurally from the reference drawing rules; no reference image files are copied. `THIRD_PARTY_NOTICES.md` records the reference project's MIT attribution and license.

This is not yet frame-for-frame parity: the Rust movement/collision model is the existing Avian2D platformer, holding DOWN disables one-way colliders globally, linked gates switch open immediately, keys use Avian2D physics instead of the source's per-tick simulation, and the rope constraint is an approximate positional solver. Reference keys can be picked up and dropped with the interact control, and must be brought to the exit. The reference stages are designed for at least two players, although the launcher accepts `--players 1` through `--players 4`. Graphics and usability have not had a graphical playthrough.

## Build and run

Install a Rust toolchain compatible with Bevy 0.20.1, then run from this directory:

```sh
cargo run --release
cargo test --all-targets
cargo run -- --smoke-test
```

Keyboard controls:

- Player 1: `A`/`D` or left/right arrows to move; `Space` or up arrow to jump; `S` to drop through one-way surfaces; `E`, `F`, or either Shift key to grab/throw.
- Player 2: `J`/`L` to move, `I` to jump, `K` to drop through, `U`, `H`, or `O` to grab/throw.
- Player 3: `Z`/`C` to move, `X` to jump, `V` to drop through, `B` to grab/throw.
- Player 4: numpad `4`/`6` to move, `8` to jump, `5` to drop through, `7` to grab/throw.
- `Escape` pauses or resumes; `R` restarts; `N` advances after the team reaches an unlocked exit.

## Interface and BCI

The Team 6 interface registers **Pico Park** and launches `mindgames-pico-park` without input-mode arguments. Choose Keyboard or BCI controls in the game menu; the simulation remains paused until selection. Keyboard mode stays local. BCI mode connects through the launcher's authenticated loopback TCP + version-1 MessagePack protocol. Only valid, fresh, emitted `task_action` messages for task `pico-park` with actions `move_left`, `move_right`, or `jump` are accepted. EEG snapshots, abstentions, `noop`, malformed/stale input, unknown actions, and disconnects remain neutral.

Blink Reversal is fail-closed: connected BCI `jump` pulses reverse gravity only on that special stage. It does not also jump there; keyboard-controlled teammates can still jump away from either supporting surface. Pause consumes pending pulses, and restart, stage changes, and disconnection restore downward gravity. The interface has no configured task classifier or usable-quality source, so BCI controls currently remain neutral; no live EEG or graphical playthrough is claimed.

LAN/networking, hand tracking, multi-headset control, audio, and all-OS/live-hardware validation are not included or verified. Headless and automated tests are software-only checks.
