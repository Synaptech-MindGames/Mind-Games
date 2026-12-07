# Team 6 EEG Interface

A Python 3.13 prototype for the interface proposed in `../../docs/interface.md`. It keeps EEG acquisition, feature extraction, the QML UI, and game processes in separate modules so games can be developed independently.

## Selected acquisition architecture

The hardware path uses BrainFlow as an embedded, replaceable backend. The interface owns headset connection management and acquisition; prefer wireless USB dongles over the Wi-Fi Shield. LSL is optional for external or network EEG streams. The prototype supports one configured BrainFlow board, one LSL stream, or CSV replay at a time. A task-action gate and game-message contract now exist, but no classifier is active or shipped. Explicit-consent session-scoped raw CSV recording is implemented; electrode-quality assessment, continuous calibration, and multi-headset support remain unimplemented. Four-headset compatibility and performance require hardware validation.

## Set up

From this directory, using the project's required Python 3.13.18:

```sh
python -m venv .venv
# Windows PowerShell: .venv\Scripts\Activate.ps1
# macOS/Linux: source .venv/bin/activate
python -m pip install -e ".[dev]"
```

To make the command available on your user `PATH` in new terminals, install this checkout with `pipx` using Python 3.13:

On macOS with Homebrew, install pipx separately from Python to avoid modifying the managed Python installation:

```sh
brew install pipx
pipx ensurepath
```

On other platforms, install pipx using the platform's recommended package manager, then run `pipx ensurepath`.

From a new terminal in this interface directory, install the editable package with Python 3.13:

```sh
pipx install --python python3.13 --editable ".[dev]"
```

On Windows PowerShell, resolve the Python 3.13 executable with the launcher:

```powershell
$python = py -3.13 -c "import sys; print(sys.executable)"
pipx install --python $python --editable ".[dev]"
```

For one-step setup from `source/Team 6/src_code`, use the invocation for your shell:

```powershell
# PowerShell: dot-source to refresh this active session's PATH
. .\install_mindgames.ps1
# Or refresh PATH after installation without reinstalling:
. .\install_mindgames.ps1 -RefreshPathOnly
```

```bat
:: CMD (run in the same cmd.exe session to keep its PATH refreshed)
install_mindgames.bat
```

```sh
# macOS Bash/Zsh: source from src_code to refresh this active shell
source ./install_mindgames.sh
```

Each installer uses pipx, adds pipx's app directory to the persistent user `PATH`, and runs `mindgames --build`. Python 3.13 is required. A child `.bat` cannot change its parent PowerShell process environment, so use the dot-sourced `.ps1` wrapper in PowerShell. Running the `.sh` as a child updates the persistent shell configuration, but sourcing it is required to update the current shell immediately.

The `mindgames` console command (also available as `mindgames-interface`) is installed into the active environment's scripts directory; activate the virtual environment before using it. The `pipx` setup above places it on your user `PATH`. A bare `mindgames` launches the interface; `mindgames run` is explicit, and `mindgames doctor` checks Python dependencies and discovers LSL EEG streams.

`mindgames --dev` installs the checkout editable with developer tools, applies Ruff's safe lint fixes, compiles every Cargo project under `source/Team 6/src_code` with the fast development profile (`opt-level=0`, debug info, incremental compilation, and verbose Cargo logs), and installs `mindgames-pico-park` into Cargo's user binary directory using the dev profile. It does not launch the UI. `mindgames --build` applies the same safe lint fixes, compiles those Rust projects with the optimized release profile (`opt-level=3`), installs the optimized Pico Park executable into Cargo's user binary directory, then builds a Python release wheel into `dist/`. Cargo keeps debug and release artifacts in separate `target/debug` and `target/release` directories and does not clean them between modes, so unchanged release artifacts are reused after `--dev`; the wheel packaging step still runs on `--build`. Keep Cargo's bin directory on `PATH` so the interface can resolve the installed game. Ruff runs as `ruff check --fix` with `unsafe-fixes=false`, and any source changes it makes are retained in the checkout. Both modes can locate the checkout from the current directory or `MINDGAMES_SOURCE_ROOT`. If pip is missing inside a virtual environment (including a pipx environment), either mode restores the bundled pip using `ensurepip`; it does not bootstrap pip into a system Python. `--build` installs the project's configured Ruff tool only inside an isolated virtual environment if it is missing; it refuses to install tools into system Python. The Rust builds require Cargo on `PATH`. After the development install, use `mindgames run` to launch the interface. When a `--dev` step fails, its command, exit code, and stdout/stderr are appended to `logs/dev-errors.log` in the interface checkout; both streams remain visible in the terminal while the command runs. When the editable development interface runs, game launch failures and nonzero exits are appended to the same log with the command, game identity, exit code when available, and up to 64 KiB of recent output from each stream. Packaged installs do not enable this runtime game logging. Repeated development failures are retained; `mindgames --build` truncates only this file before beginning the release build.

Build workflow progress is colored on interactive terminals. Cargo and Ruff output keep their colors in both modes; `NO_COLOR=1` disables colors, and `FORCE_COLOR=1` forces them when output is redirected. ANSI color codes are stripped from saved development-error logs.

## Try it without a headset

From the home screen, choose **Connect**, then **Choose CSV replay** and select `../S1R1I1_1.csv`. Choose **Review** to inspect the replayed waveform and signal summaries. The replay reader accepts a header followed by either 16 channel columns or a sample-index column plus 16 channels. It plays at the file's configured sample rate (125 Hz by default). This is a transport/UI smoke test, not a validation of a focus classifier.

To exercise BrainFlow without a headset, choose **Connect**, enter board ID `-1`, and select **Connect BrainFlow**; this uses BrainFlow's Synthetic Board and does not represent real EEG. For hardware, enter the board ID listed by BrainFlow and its optional serial port. Device-specific connection parameters must match that board's BrainFlow configuration. Choose **Play** to select and launch a mini-game.

For the current prototype's LSL input, publish a Lab Streaming Layer stream with content type `EEG`. The interface connects automatically if exactly one EEG stream is present. If several are visible, enter the exact stream name first. LSL clock synchronization is applied to timestamps; an irregular/unspecified sample rate is displayed but is not used for frequency or rolling-window task features.

## Signal interpretation

BrainFlow's `DataFilter` filters a rolling four-second window and calculates normalized theta (4–8 Hz), alpha (8–13 Hz), and beta (13–30 Hz) band powers. The UI does **not** turn these into a focus/relaxation score: those interpretations require a separate, validated experiment. A valid numeric stream is not the same as good electrode contact. In addition to rejecting malformed/non-finite chunks, the processor warns when a channel is exactly constant across a full regular-sample window; it uses no amplitude threshold. This narrow warning does not assess electrode contact, impedance, artifacts, or clinical quality, and absence of a warning never marks signal quality usable. The waveform is drawn with Qt Quick Canvas for the first prototype; Qt Graphs migration is deferred because `GraphsView` crashed with the installed Qt 6.12 runtime during its smoke test.

The target real-time stack centralizes BrainFlow DataFilter, NumPy, and SciPy in the interface, with each filter/feature stage performed once. MNE-Python is reserved for offline research, advanced signal analysis, and algorithm validation. MNE-RT's `AdaptiveLMSFilter`, `ASRDenoiser`, and `ORICA` remain experimental candidates to adapt to BrainFlow chunks without adopting its MNE-LSL stream layer; these methods are not part of the current prototype. The target design keeps neural EEG and physical-input detection on separate paths and preserves raw/intentional-control data while artifact corrections are derived outputs; see `../../docs/interface.md` for the candidate catalogue and evaluation criteria. These separate paths and artifact-handling features are planned, not implemented in the current prototype.

The target interface keeps preprocessing and classification centralized, with interchangeable task-specific candidates: Scikit-learn for traditional models, PyTorch with Braindecode for advanced EEG-specific models, and River for online adaptation from reliable labels; MOABB supports benchmarking. Automatic selection and confidence fallback are task-specific, not based on a universal classifier. The injectable action gate requires per-task held-out group validation, measured accuracy/latency/resource limits, verified usable signal quality, and sufficient confidence; otherwise it returns `noop`. The current sources do not assert usable electrode quality, and the application configures no classifier, so it emits no interpreted actions. Calibration will continuously adapt baseline estimates, normalization, and drift compensation during gameplay and normal signal use, without manual calibration or persistent individual profiles. Its effectiveness requires experimental validation; adaptive calibration is not implemented.

The target feature registry selects task-specific features, electrodes, frequency ranges, windows, and combinations using held-out accuracy, latency, and resource usage; it computes only required features and reuses matching shared calculations. In addition to normalized band powers and their variation, the current processor can compute requested zero-based channel features from its rolling raw window: demeaned RMS, peak-to-peak, waveform length, and Hjorth activity/mobility/complexity. Unrequested values are not calculated; task features stay internal and are not sent in EEG game snapshots. `chN` uses zero-based source-channel order, not a guaranteed anatomical electrode label; verify each board's mapping before configuring a task. These are candidate features, not validated controls.

`mindgames_interface.marked_trials.extract_marked_feature_trials` can derive in-memory task-specific trials from one consented raw CSV and its event sidecar. The caller must supply the exact event-label-to-action mapping, a participant/session hold-out group ID, the source sample rate, and half-open window offsets; the sample rate is not embedded in the raw CSV. It extracts only the task's requested band/time-domain features and reports incomplete, non-finite, or irregular windows per marker without changing either file. Its default sample-interval tolerance is 5% of the declared period and is caller-configurable. Operator annotations are not automatically treated as ground truth; mapping and trial boundaries need independent review before evaluation.

`mindgames_interface.training` provides generic task-candidate benchmarking over caller-supplied, consented labeled feature trials using leave-one-group-out folds; factories are re-created for each fold and the final fit, so learned preprocessing must be inside each estimator's `fit` and sees only training groups. It reports group-mean/worst-group accuracy and maximum inference latency. A model is returned only when task thresholds pass and the caller supplies externally measured peak process memory for the candidate workload, including final refit; without that measurement, selection fails closed. Group IDs should represent the desired participant/session hold-out. Neither extraction nor evaluation is wired into app startup, and the project supplies no independently validated labeled trials or production candidate. Synthetic tests verify software behavior only. Additional spectral, spatial, event-related, and learned feature families remain unimplemented. See `../../docs/interface.md` for feature families and library roles.

## Mini-game boundary

The interface-to-game channel uses loopback TCP + version-1 MessagePack. The interface starts registered child processes with Qt `QProcess`. Add a Python or Rust game to `mindgames_interface/games.json` using a `program` and an argument array; `{python}` selects the current interpreter, while executable paths may be absolute or relative to the interface directory. Optional `working_directory` is also relative to that directory. The launcher passes the loopback endpoint in `MINDGAMES_HOST` and `MINDGAMES_PORT` plus a one-time `MINDGAMES_TOKEN`. Games first send a version-1 MessagePack `hello` frame with that token. Frames use a four-byte unsigned big-endian payload length followed by one MessagePack map. Version 1 EEG messages contain a timestamp, sample count/rate, latest channel values, normalized band powers, and a transport-validity label. A separate version-1 `task_action` frame carries the task, source, timestamp, action, confidence, status, and abstention reason. It is forwarded only when application code configures a task; the default app has no task or model configured, and games should treat `noop`/`abstained` as a neutral fallback. The target protocol supports games choosing raw EEG, processed features, interpreted actions, or a combination. Arguments are passed directly to `QProcess`; no shell command is used. The protocol smoke-test client is `mindgames_interface.games.protocol_demo`.

On the **Play** screen, each registered game appears as a responsive banner. Hover to reveal **Launch**, then click anywhere on the banner to start that game.

**Pico Park** is the single game registered in the launcher and starts as `mindgames-pico-park` with no mode-specific launch arguments. Both `mindgames --dev` and `mindgames --build` compile and install it automatically; for a manual fallback, run `cargo install --path .` from `../pico_park`. Ensure Cargo's bin directory is on `PATH` before launching the interface. After launch, choose **Keyboard** or **BCI controls** inside the game (or press `K` or `B`); hand tracking is not available yet. Keyboard stays local and does not connect to the EEG interface; BCI selection opens the authenticated bridge. The current interface has no configured classifier/usable-quality evidence, so BCI controls stay neutral until the interface emits validated task actions. `cargo test` runs gameplay/protocol and subprocess launch smoke tests; `cargo run -- --smoke-test` checks headless setup and uses the authenticated handshake when the interface endpoint environment is present. See `../docs/pico_park.md` for the mode mapping and explicit LAN/hand-tracking limitations.

The interface sends a connected game only the latest channel sample, not the raw recording history. Raw EEG recording is off by default: the user must choose a new local CSV destination and confirm that every participant consented before connecting. A successful session records source samples and timestamps before any processing, flushes each chunk, and creates files exclusively so existing files are never overwritten. The plaintext EEG CSV contains no participant identity or task labels and is sensitive data. While recording, the operator can add a separate `<stem>.events.csv` sidecar with normalized labels and the latest source-sample timestamp. The sidecar opens on the first marker and refuses overwrites; a collision is reported and does not stop raw capture. Markers reflect operator annotations at the latest sample delivered to the UI, not exact click times or verified ground truth. If consent, destination, or raw-file creation is unavailable, acquisition does not silently continue as an unrecorded requested session. SQLite continues to store only local session start/end metadata and source labels under the current user's application-data directory, and does not link the CSV to participant identity.

## Checks

```sh
ruff check .
pytest
```

The tests use replay/synthetic data and do not need an EEG headset. Live LSL validation still requires an LSL EEG outlet. BrainFlow Synthetic Board validates the software path only; a physical headset and four-headset compatibility/performance require separate hardware validation.
