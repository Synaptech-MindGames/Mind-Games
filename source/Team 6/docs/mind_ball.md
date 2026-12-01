# Game plan

the core of the project.

so as decided in interface, the game should be modular: the interface owns BrainFlow headset acquisition and sends game data over TCP + MessagePack. Build Mindball as a custom Rust + Bevy game process; it consumes interface-provided control actions and does not duplicate EEG acquisition, processing, or classification.

But its chill. we thrive under unpaid volunteer work.

## Open-source references

No clearly licensed direct Mindball implementation was found. Use these MIT-licensed projects as design references, not dependencies:
- [Physball](https://github.com/Kneelawk/physball) — Rust + Bevy rolling-ball physics and game-state patterns.
- [Mindrun](https://github.com/computational-neuroimaging-lab/mindrun) — EEG-game feedback and player/match-flow patterns; its signal-to-control mapping does not establish a validated focus score.

## Game modes

1. Single-player — solo practice: move the ball toward a goal before the timer expires.
2. Competitive — opposing players or teams push the ball toward opposing goals; first to score wins.
3. Cooperative — players combine their valid control actions to move the ball toward a shared goal before the timer expires.

Use only validated task-specific control actions from the interface. Until those are available, use simulated/replay inputs; do not label a frequency band as focus or assume gamma is a control signal.
