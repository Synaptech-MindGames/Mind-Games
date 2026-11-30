# Game plan

so obviously we are competing against the other teams and must therefore create the best architecture and 'interface' to both play mindball, and other minigames we add later.

We originally decided with Python as the language to use (it's extremely easy to use) and we are gonna stick with it. I am thinking using it as the language for the interface, with the games themselves being modular. That way we can have them be standalone if need be so AI can iteratively test them, and not just restart the interface everytime. (we can also include a CLI for the ai's to run the modular minigames, or add 'doctor' commands)

And the interface should be able to launch minigames made in python and rust for now, with other adaptors potentially added later

The interface will own headset connection management, data acquisition, multi-headset management, and reconnection. BrainFlow is the embedded, replaceable hardware backend; LSL is only an optional path for external or network EEG streams. The interface sends EEG data to games using TCP + MessagePack.

- EEG acquisition - BrainFlow (embedded, replaceable hardware backend)
- Optional EEG streaming - LSL (external or network sources)
- Wireless hardware - Prefer wireless USB dongles over the Wi-Fi Shield
- Four-headset compatibility and performance - Require hardware validation
- Language - Python 3.13
- Graphical Framework - PySide6
- UI - Qt Quick / QML
- Real-time EEG processing - BrainFlow DataFilter + NumPy + SciPy (centralized in the interface)
- Offline research/advanced analysis/algorithm validation - MNE-Python
- Interface-to-game - TCP + MessagePack
- Game launching - QProcess
- Database - SQLite (built-in sqlite3)
- CLI for AI - Typer
- EEG Graphs - Qt Graphs
- Testing - ruff + pytest
- Deployment - pyside6-deploy

### Open-source references

Keep the custom PySide6/QML interface, modular game launcher, and TCP + MessagePack game boundary. Reuse BrainFlow's `BoardShim` and `DataFilter` for replaceable board acquisition and signal processing, including its file-stream/playback patterns where compatible. Use MNE-Python for offline research, advanced signal analysis, and algorithm validation. For optional external/network LSL input, use MNE-LSL's ring-buffer, timestamp-correction, and recovery patterns as references, not as required hardware or game transport. The MNE-RT distribution depends on MNE-LSL, so adapt its chunk-based denoisers to BrainFlow data rather than adopting its `RTStream`/LSL layer; LSL is not required for the algorithms.

- https://github.com/brainflow-dev/brainflow
- https://github.com/mne-tools/mne-python
- https://github.com/mne-tools/mne-lsl
- https://github.com/mne-rt-org/mne-rt

### EEG processing and game input

The interface owns the full signal pipeline: acquisition, preprocessing and feature extraction, and classification. Use BrainFlow DataFilter for supported operations, NumPy for arrays and feature math, and SciPy for selected operations not already covered; apply each filter and feature stage once rather than repeating processing across libraries or games. Games can receive any combination of raw EEG samples, processed features, and interpreted actions over TCP + MessagePack; game processes consume these outputs rather than doing EEG processing or classification themselves. Interpreted actions come from the classifier; band power alone is not a focus label.

Evaluate MNE-RT's `AdaptiveLMSFilter` for artifacts with a clean reference channel, `ASRDenoiser` for transient artifacts when an automatically available clean baseline is suitable, and `ORICA` for online source separation with experimentally validated artifact-component selection. Adapt these chunk-level algorithms to BrainFlow data without MNE-RT's LSL transport. Compare candidates on labeled replay data for artifact reduction, preservation of clean EEG/features, and latency/CPU; select the processing path experimentally and do not stack methods by default.

### Recording and calibration

Raw EEG recording is off by default and requires explicit consent from every participant being recorded. With consent, save session-scoped recordings for replay, debugging, or classifier training.

During gameplay and normal signal use, calibration runs automatically and continuously, adapting baseline estimates, normalization, and drift compensation. It requires no manual calibration or persistent individual profiles; keep adaptive state session-scoped. Calibration effectiveness requires experimental validation.
