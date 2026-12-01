# Mind-Games co-op park

A small playable 2D co-op platform course built with Rust, Bevy 0.20.1, Avian2D 0.8, and Leafwing Input Manager 0.22.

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
- `R` restarts the level.

Find the key on the platforms, then bring every active player to the exit. Players that fall off the level respawn at their starting positions. `--players` accepts 1–4.

The Team 6 interface registers one `Pico Park` game and launches `mindgames-pico-park` without input-mode arguments. Install it with `cargo install --path .` from this directory, and ensure Cargo's bin directory is on `PATH`. After launch, choose **Keyboard** or **BCI controls** in the game menu (or press `K` or `B`). Keyboard mode stays local and does not connect to the EEG interface. BCI mode connects using the launcher's `MINDGAMES_HOST`, `MINDGAMES_PORT`, and one-time `MINDGAMES_TOKEN`. It accepts only version-1 `task_action` messages for task `pico-park` whose status is `emitted`, whose timestamp and confidence are valid, and whose action is `move_left`, `move_right`, or `jump`. Abstention, `noop`, unknown actions, malformed messages, stale actions, and disconnects leave the BCI-controlled player neutral. EEG snapshots are ignored. No task classifier or usable-quality source is configured in the current interface, so BCI mode does not currently produce movement actions. Hand tracking is not available yet.

LAN hosting/client synchronization, Lightyear integration, multi-headset input, audio, and cross-platform/live-hardware validation are not included in this first playable slice. The game has only been exercised by software tests on the available development environment; support for every target OS is not claimed.
