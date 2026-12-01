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
- Task-specific feature extraction - BrainFlow, NumPy, SciPy, MNE-Python, pyRiemann, and PyWavelets
- Offline research/advanced analysis/algorithm validation - MNE-Python
- Traditional EEG classification - Scikit-learn
- Advanced EEG-specific models - PyTorch + Braindecode
- Online model adaptation - River (reliable labeled feedback)
- EEG benchmarking - MOABB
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
- https://github.com/scikit-learn/scikit-learn
- https://github.com/pytorch/pytorch
- https://github.com/braindecode/braindecode
- https://github.com/online-ml/river
- https://github.com/NeuroTechX/moabb
- https://github.com/pyRiemann/pyRiemann
- https://github.com/PyWavelets/pywt

### EEG processing and game input

The interface owns the full signal pipeline: acquisition, preprocessing and feature extraction, and classification. Use BrainFlow DataFilter for supported operations, NumPy for arrays and feature math, and SciPy for selected operations not already covered; apply each filter and feature stage once rather than repeating processing across libraries or games. Games can receive any combination of raw EEG samples, processed features, and interpreted actions over TCP + MessagePack; game processes consume these outputs rather than doing EEG processing or classification themselves. Interpreted actions come from the classifier; band power alone is not a focus label.

#### Task-specific feature extraction

Keep feature extraction modular and centralized in the interface. Use BrainFlow, NumPy, and SciPy for the live signal path; MNE-Python for offline epoching, advanced analysis, and validation; pyRiemann for covariance features; PyWavelets for wavelet features; Scikit-learn for traditional feature pipelines; and PyTorch with Braindecode for learned neural features. Candidate feature families are:

- Spectral — absolute and relative band power, power spectral density (PSD), band ratios, spectral entropy, and cross-channel coherence.
- Time-domain — amplitude, peak detection, RMS, waveform length, and Hjorth parameters.
- Spatial/time-frequency — common spatial patterns (CSP), filter-bank CSP (FBCSP), Riemannian covariance, and wavelets.
- Event-/paradigm-based and learned — event-related potentials (ERP), canonical correlation analysis (CCA), and learned neural features.

Each task specifies candidate electrodes, frequency ranges, processing-window lengths/overlap, and feature combinations. Automatically benchmark and select these per task using held-out accuracy, end-to-end latency, and resource usage; use MOABB where the dataset/paradigm matches, then validate with consented, task-labeled recordings and subject/session-separated splits. Compute only features required by the active task and reuse shared windows, filtered signals, spectra, or covariance calculations when their inputs and parameters match; do not recompute them in games.

Detect and track bad EEG channels automatically with rolling per-channel quality measures, retaining channel values and quality flags. Evaluate MNE-RT's `AdaptiveLMSFilter` only when a suitable artifact-reference channel is available and is not itself an intentional control; calibrate `ASRDenoiser` from automatically selected high-quality, low-artifact neutral windows; compare ASR with offline MNE-Python ICA and online MNE-RT `ORICA` using experimentally validated component selection. Adapt chunk processors to BrainFlow/NumPy/SciPy data without MNE-RT's LSL transport. For each consented replay, compare uncorrected data and one correction candidate at a time on matched clean and labeled-artifact windows. Measure artifact reduction, neural/intentional-control preservation, false suppression, latency, and compute; test LMS, ICA/ORICA, and ASR separately rather than stacking them by default.

Expose interchangeable classifiers through a common task-specific interface, with a separate candidate pool for each detection task: Scikit-learn for traditional EEG classification, PyTorch with Braindecode for advanced EEG-specific models, and River for online adaptation when reliable labels are available. Use MOABB for standardized offline feature/classifier benchmarking where datasets and tasks match, then validate candidates on consented, task-labeled recordings with subject/session-separated splits where appropriate.

Automatically select among candidates per task using held-out task-specific performance, calibrated confidence, latency, and resource cost; do not hardcode a universal winner. Emit an action only when signal quality and its validated task confidence threshold pass; otherwise abstain, use the game's neutral/no-op fallback, and record the suppression. Choose CPU or GPU per candidate from measured end-to-end benefit, retaining CPU execution where GPU offers no benefit.

#### Current prototype boundary

The interface now has a `TaskActionPipeline` contract: a per-task definition selects from normalized band powers, their variation, and requested zero-based channel features. The rolling-window processor can calculate demeaned RMS, peak-to-peak amplitude, waveform length, and Hjorth activity/mobility/complexity only when requested; these raw-window candidates are kept internal and are not added to EEG game snapshots. An injected classifier must provide held-out group-split accuracy, inference latency, and memory evidence within that task's own limits, and meet its minimum held-out group count (three by default; a task may raise it, but cannot lower it below two). This count is a safety floor, not proof of statistical sufficiency. Runtime inference latency and confidence are gated too. Poor/unverified quality, absent or mismatched models/features, invalid predictions, or low confidence become a `noop`/abstained version-1 `task_action` message, forwarded by the game launcher. The gate runs outside the UI thread.

This is infrastructure, not a validated EEG controller: the shipped app configures no task or classifier, and current acquisition sources do not mark electrode quality as usable, so no interpreted actions are emitted. `marked_trials.py` can derive in-memory task-specific feature trials from a consented raw CSV and event sidecar only when the caller supplies the event-to-action mapping, group ID, source sample rate, and window offsets. The source files remain unchanged; incomplete, non-finite, or irregular windows are rejected per marker, and only task-requested features are returned. Its default interval tolerance is 5% of the caller-declared sample period and is configurable; the raw CSV does not store that sample rate. These operator annotations are not verified ground truth and require independent label/boundary review. The offline `training.py` module accepts caller-supplied in-memory labeled feature trials and candidate factories. It evaluates leave-one-group-out folds, reports mean/worst-group accuracy and maximum inference latency, and refits only a task-qualified candidate. It creates a fresh estimator for each fold; learned preprocessing must remain inside `fit` so it sees training groups only. Its caller must supply an external peak process-memory measurement for the candidate workload, including final refit; without it, no model is selected. Neither extraction nor evaluation is wired to app startup, and no independently validated participant-labeled trials or production candidates are supplied. The processor only warns about channels that are exactly constant over a full regular-sample window; it does not assess contact, impedance, saturation, or artifacts and never marks a channel usable. Broader automatic channel-quality assessment and additional spectral/spatial/event-related/learned feature families remain unimplemented. Tests include a synthetic sidecar-to-feature-trial-to-held-out-candidate flow, a simulated replay through the real processor and game adapter, and a runtime quality-gate check that still abstains before model inference; they verify software contracts and safe abstention only, not EEG control. Real task labels, held-out participant/session evaluation, and live-headset quality checks remain necessary before enabling a gameplay model.

### Neural and physical input paths

Keep neural EEG and physical inputs as separate, timestamped paths. The neural path processes BrainFlow EEG through channel-quality flags, selected artifact correction, feature extraction, and neural classification. The physical-input path uses dedicated movement/ocular/facial sensors or explicitly designated raw/auxiliary channels and event markers with its own detectors; it does not pass through neural filters or classifiers. Correlate paths for evaluation and combine them only at the game-output boundary with their source labels. An EEG movement artifact alone is not evidence of a neural class or a validated physical command.

Artifact correction writes channel masks, artifact annotations, cleaned EEG, and classifier decisions as derived data; never overwrite raw streams or separately detected intentional-control events.

### Candidate game inputs and evaluation

Record each candidate as a separate timestamped ground-truth event: path/source, label, cue/stimulus or external event marker, onset/offset, side/direction, sustained duration, repetitions, and a task-defined intensity/effort scale where applicable. Store matching channel-quality/artifact flags, predicted label/confidence, and suppression outcome. Include idle/rest and non-target trials for false-positive measurement.

**Physical-input candidates**
- Hands — twitching, clenching, opening, flexing, relaxing, finger tapping, individual finger movement (record the finger), pinching, and wrist rotation. Label left/right, direction, sustained holds, repetitions/rate, and intensity where measurable.
- Arms — flexing, extending, lifting, lowering, elbow bending, and shoulder shrugging. Label left/right, direction, holds, repetitions, and movement intensity/range.
- Feet and legs — toe curling, foot tapping, foot flexion, ankle rotation, and leg lifting. Label left/right, direction, holds, repetitions, and intensity/range.
- Eyes — single, double, and repeated blinking; winking; prolonged eye closure; looking left, right, up, and down; and visual fixation. Record wink side, blink count, gaze direction, and closure/fixation duration.
- Face — smiling, frowning, eyebrow raising, squinting, and nose scrunching. Record left/right variants where applicable, duration, repetitions, and intensity where measurable.
- Jaw — clenching, opening, and closing. Record side where observable, duration, repetitions, and intensity where measurable.
- Head — nodding, shaking, tilting, and turning. Record left/right direction, holds, repetitions, and movement intensity/amplitude.

**Neural-signal candidates**
- Motor imagery — imagined hand, arm, finger, foot, and leg movements. Label laterality, cue, sustained trial duration, repetitions, and no-movement controls.
- Cognitive activity — selective, sustained, alternating, divided, and goal-directed attention; relaxation; mental arithmetic; visualization; and mental workload. Record prompt/condition, duration, task outcome or difficulty, and workload self-report where applicable; do not assign a focus label to a frequency band.
- Stimulus responses — SSVEP, P300, and auditory evoked responses. Record stimulus identity and onset/offset, target/non-target status, frequency or audio markers, and response window.

Evaluate every candidate and applicable variant for detection accuracy, end-to-end latency, false positives during idle/non-target trials, repeatability across trials/sessions, player comfort, and practical gameplay usability. Do not assume the available EEG headset can distinguish every candidate; mark inputs unsupported or experimental until labeled trials demonstrate reliable detection.

The prototype now offers session-scoped raw CSV recording, off by default. The user must choose a new destination and attest that every participant consented; the worker exclusively creates the file, writes incoming samples and timestamps before processing, flushes each chunk, and closes it on stop or failure. The operator may add event annotations during recording; these are written to a separate `<stem>.events.csv` sidecar with the latest source-sample timestamp and a normalized free-text label. The sidecar is also created exclusively and flushed per marker; a collision is reported without stopping raw capture. These annotations refer to the latest sample delivered to the UI, not exact click time or verified ground truth, and do not replace stimulus/task markers or participant/session labels. The plaintext EEG CSV contains no participant identity or labels. SQLite stores only session metadata. Raw files and annotations are sensitive and must be handled under the applicable consent and data-handling plan. Preserve raw/intentional-control data; any later channel masks, artifact annotations, or corrected signals must remain separately derived outputs.

During gameplay and normal signal use, calibration runs automatically and continuously, selecting high-quality, low-artifact neutral windows to adapt baseline estimates, normalization, and drift compensation. Hold calibration if no suitable clean window is available. Keep calibration and River's online model state session-scoped; River updates require reliable task labels or feedback. Do not require manual calibration or persistent individual profiles. Calibration effectiveness and online adaptation require experimental validation.
