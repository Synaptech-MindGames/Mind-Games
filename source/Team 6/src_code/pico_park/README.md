# Mind-Games co-op park

A local 2D co-op platform game with four authored stages, built with Rust, Bevy 0.20.1, Avian2D 0.8, and Leafwing Input Manager 0.22.

## Build and run

Install a Rust toolchain compatible with Bevy 0.20.1, then run from this directory:

```sh
cargo run --release
cargo test
cargo run -- --smoke-test
```

Keyboard controls:

- Player 1: `A` / `D` to move, `Space` to jump.
- Player 2: left/right arrows to move, right `Shift` to jump.
- Player 3: `J` / `L` to move, `I` to jump.
- Player 4: numpad `4` / `6` to move, numpad `8` to jump.
- `Escape` pauses or resumes; `R` restarts the current level, including while paused.
- `N` advances after every active player reaches the unlocked exit; after the final stage, it returns to the first.

The authored stages are defined in `src/levels.rs`: First Steps introduces platform traversal, Tandem Rise puts the key on a high ledge that encourages player stacking, Switchback adds a spike hazard, and Blink Reversal puts the key on a ceiling route. In Blink Reversal, each accepted BCI `jump` task-action pulse flips gravity only while BCI mode is selected and the interface is connected; keyboard mode and disconnection keep the switch locked. The BCI-controlled player's jump action is reserved for flipping gravity, while keyboard teammates can still jump relative to the current gravity. Grounding, variable jump assistance, and out-of-bounds recovery account for either gravity direction. Pauses consume pending pulses; restart, leaving the stage, or disconnecting restores downward gravity. All players must collect the key and regroup at the exit. Falling or touching spikes returns a player to their stage spawn. The fixed-step movement motor uses acceleration, a speed cap, ground/air friction, jump buffering, coyote time, variable-height jumps, and Avian contact-based grounding. `--players` accepts 1–4.

`src/visuals.rs` builds original pixel-art player, terrain, key, hazard, exit, and starfield images at runtime; no third-party art is bundled. The characters use four team colors with facing and jump-pose feedback, keys float, and exits change color when unlocked. A responsive mode-selection panel, level/objective HUD, and pause overlay provide controls and current BCI-neutral status. The orthographic camera maintains a minimum world view as the window aspect ratio changes.

The Team 6 interface registers one `Pico Park` game and launches `mindgames-pico-park` without input-mode arguments. Install it with `cargo install --path .` from this directory, and ensure Cargo's bin directory is on `PATH`. After launch, choose **Keyboard** or **BCI controls** in the game menu (or press `K` or `B`). The simulation stays paused until a mode is chosen, while the menu remains responsive. Keyboard mode stays local and does not connect to the EEG interface. BCI mode connects using the launcher's `MINDGAMES_HOST`, `MINDGAMES_PORT`, and one-time `MINDGAMES_TOKEN`. It accepts only version-1 `task_action` messages for task `pico-park` whose status is `emitted`, whose timestamp and confidence are valid, and whose action is `move_left`, `move_right`, or `jump`. Abstention, `noop`, unknown actions, malformed messages, stale actions, and disconnects leave the BCI-controlled player neutral. Every accepted `jump` message is also counted as an individual blink pulse for Blink Reversal, even when several arrive before one game update. EEG snapshots are ignored. No task classifier or usable-quality source is configured in the current interface, so BCI mode does not currently produce movement actions and the gravity puzzle cannot be activated in the current setup. The in-game BCI status reports connection, abstention, and action expiry, with neutral controls called out explicitly. Hand tracking is not available yet.

LAN hosting/client synchronization, Lightyear integration, multi-headset input, audio, and cross-platform/live-hardware validation are not included in this first playable slice. The game has only been exercised by software tests on the available development environment; support for every target OS is not claimed.
