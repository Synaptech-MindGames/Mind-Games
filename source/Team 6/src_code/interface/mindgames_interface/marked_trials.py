"""Extract task-selected feature trials from consented EEG and annotation CSV files."""

from __future__ import annotations

import csv
import math
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from numbers import Real
from pathlib import Path

import numpy as np
from numpy.typing import NDArray

from .actions import TaskDefinition
from .features import extract_time_domain_features
from .processing import BANDS, _brainflow_band_powers
from .training import LabeledFeatureTrial

BandpowerFunction = Callable[
    [NDArray[np.float64], int], tuple[NDArray[np.float64], NDArray[np.float64]]
]


@dataclass(frozen=True, slots=True)
class RejectedMarkedTrial:
    """One mapped event that could not produce a complete feature window."""

    marker_row: int
    marker_label: str
    reason: str


@dataclass(frozen=True, slots=True)
class MarkedTrialExtraction:
    """In-memory trials plus explicit omissions; source files are never modified."""

    trials: tuple[LabeledFeatureTrial, ...]
    rejected: tuple[RejectedMarkedTrial, ...]
    ignored_marker_count: int


def extract_marked_feature_trials(
    raw_csv_path: str | Path,
    event_csv_path: str | Path,
    task: TaskDefinition,
    *,
    group_id: str,
    marker_to_action: Mapping[str, str],
    sample_rate: int,
    window_start_offset_seconds: float,
    window_end_offset_seconds: float,
    max_interval_error_fraction: float = 0.05,
    bandpower_fn: BandpowerFunction = _brainflow_band_powers,
) -> MarkedTrialExtraction:
    """Derive caller-labeled windows without deciding that operator annotations are ground truth.

    The caller must explicitly supply the event-to-action mapping, held-out group id, nominal
    sample rate, and half-open window offsets around each marker. Unmapped annotations are
    ignored. Samples stay in memory only long enough to calculate the requested task features;
    every mapped marker that is incomplete or invalid is returned with a rejection reason.
    """
    normalized_mapping = _validate_request(
        group_id,
        marker_to_action,
        sample_rate,
        window_start_offset_seconds,
        window_end_offset_seconds,
        max_interval_error_fraction,
        bandpower_fn,
        task,
    )
    markers, ignored_count = _read_event_markers(event_csv_path, normalized_mapping)
    windows = _build_windows(
        markers,
        window_start_offset_seconds,
        window_end_offset_seconds,
    )
    trials, rejected = _extract_from_recording(
        raw_csv_path,
        windows,
        task,
        group_id.strip(),
        sample_rate,
        max_interval_error_fraction,
        bandpower_fn,
    )
    return MarkedTrialExtraction(tuple(trials), tuple(rejected), ignored_count)


def _validate_request(
    group_id: str,
    marker_to_action: Mapping[str, str],
    sample_rate: int,
    window_start: float,
    window_end: float,
    max_interval_error_fraction: float,
    bandpower_fn: BandpowerFunction,
    task: TaskDefinition,
) -> dict[str, str]:
    if not isinstance(group_id, str) or not group_id.strip():
        raise ValueError("a non-empty held-out group id is required")
    if not isinstance(marker_to_action, Mapping) or not marker_to_action:
        raise ValueError("an explicit marker-to-action mapping is required")
    normalized_mapping: dict[str, str] = {}
    for marker, action in marker_to_action.items():
        if not isinstance(marker, str) or not marker.strip():
            raise ValueError("marker mapping keys must be non-empty strings")
        normalized_marker = " ".join(marker.split())
        if normalized_marker in normalized_mapping:
            raise ValueError("marker mapping contains duplicate normalized labels")
        if not isinstance(action, str) or action not in task.action_labels:
            raise ValueError("mapped actions must match the task action labels")
        normalized_mapping[normalized_marker] = action
    if isinstance(sample_rate, bool) or not isinstance(sample_rate, int) or sample_rate <= 0:
        raise ValueError("sample_rate must be a positive integer supplied by the caller")
    if not _finite_real(window_start) or not _finite_real(window_end) or window_end <= window_start:
        raise ValueError("window offsets must be finite and end after start")
    if (
        not _finite_real(max_interval_error_fraction)
        or not 0.0 <= float(max_interval_error_fraction) < 1.0
    ):
        raise ValueError("max_interval_error_fraction must be finite and in [0, 1)")
    if not callable(bandpower_fn):
        raise ValueError("bandpower_fn must be callable")
    return normalized_mapping


def _read_event_markers(
    path: str | Path,
    marker_to_action: Mapping[str, str],
) -> tuple[list[tuple[int, float, str, str]], int]:
    markers: list[tuple[int, float, str, str]] = []
    ignored = 0
    previous_timestamp = -math.inf
    with Path(path).expanduser().open("r", encoding="utf-8-sig", newline="") as source:
        reader = csv.reader(source)
        if next(reader, None) != ["timestamp", "label"]:
            raise ValueError("event sidecar must have timestamp,label columns")
        for row_number, row in enumerate(reader, start=2):
            if len(row) != 2:
                raise ValueError(f"event sidecar row {row_number} must contain two columns")
            try:
                timestamp = float(row[0])
            except (TypeError, ValueError, OverflowError) as error:
                message = f"event sidecar row {row_number} has an invalid timestamp"
                raise ValueError(message) from error
            label = " ".join(row[1].split())
            if not math.isfinite(timestamp) or timestamp < previous_timestamp:
                raise ValueError("event sidecar timestamps must be finite and non-decreasing")
            if not label or len(label) > 120 or "\x00" in label:
                raise ValueError(f"event sidecar row {row_number} has an invalid label")
            previous_timestamp = timestamp
            if label not in marker_to_action:
                ignored += 1
                continue
            markers.append((row_number, timestamp, label, marker_to_action[label]))
    return markers, ignored


def _build_windows(
    markers: list[tuple[int, float, str, str]],
    window_start: float,
    window_end: float,
) -> list[tuple[int, float, float, str, str]]:
    windows = [
        (row_number, timestamp + window_start, timestamp + window_end, label, action)
        for row_number, timestamp, label, action in markers
    ]
    previous_end: float | None = None
    for _, start, end, _, _ in windows:
        if not math.isfinite(start) or not math.isfinite(end) or end <= start:
            raise ValueError("event timestamps and offsets produced invalid trial bounds")
        if previous_end is not None and start < previous_end:
            raise ValueError("mapped marker windows overlap; choose non-overlapping offsets")
        previous_end = end
    return windows


def _extract_from_recording(
    path: str | Path,
    windows: list[tuple[int, float, float, str, str]],
    task: TaskDefinition,
    group_id: str,
    sample_rate: int,
    max_interval_error_fraction: float,
    bandpower_fn: BandpowerFunction,
) -> tuple[list[LabeledFeatureTrial], list[RejectedMarkedTrial]]:
    trials: list[LabeledFeatureTrial] = []
    rejected: list[RejectedMarkedTrial] = []
    with Path(path).expanduser().open("r", encoding="utf-8-sig", newline="") as source:
        reader = csv.reader(source)
        header = next(reader, None)
        if header is None or len(header) < 2:
            raise ValueError("raw EEG CSV must contain timestamp and at least one channel")
        channel_count = len(header) - 1
        expected_header = ["timestamp", *(f"ch{index}" for index in range(channel_count))]
        if header != expected_header:
            raise ValueError("raw EEG CSV must use timestamp,ch0,ch1,... columns")

        current_window = 0
        window_samples: list[list[float]] = []
        window_timestamps: list[float] = []
        previous_timestamp = -math.inf
        for row_number, row in enumerate(reader, start=2):
            if len(row) != channel_count + 1:
                raise ValueError(f"raw EEG row {row_number} has an unexpected column count")
            try:
                timestamp = float(row[0])
                channels = [float(value) for value in row[1:]]
            except (TypeError, ValueError, OverflowError) as error:
                raise ValueError(f"raw EEG row {row_number} contains non-numeric data") from error
            if not math.isfinite(timestamp) or timestamp <= previous_timestamp:
                raise ValueError("raw EEG timestamps must be finite and strictly increasing")
            previous_timestamp = timestamp

            while current_window < len(windows) and timestamp >= windows[current_window][2]:
                _finish_window(
                    windows[current_window],
                    window_samples,
                    window_timestamps,
                    task,
                    group_id,
                    sample_rate,
                    max_interval_error_fraction,
                    bandpower_fn,
                    trials,
                    rejected,
                )
                current_window += 1
                window_samples = []
                window_timestamps = []
            if current_window >= len(windows):
                continue
            _, start, end, _, _ = windows[current_window]
            if start <= timestamp < end:
                window_samples.append(channels)
                window_timestamps.append(timestamp)

        if current_window < len(windows):
            _finish_window(
                windows[current_window],
                window_samples,
                window_timestamps,
                task,
                group_id,
                sample_rate,
                max_interval_error_fraction,
                bandpower_fn,
                trials,
                rejected,
            )
            current_window += 1
            while current_window < len(windows):
                _reject(
                    windows[current_window],
                    "recording ended before the trial window",
                    rejected,
                )
                current_window += 1
    return trials, rejected


def _finish_window(
    window_spec: tuple[int, float, float, str, str],
    samples: list[list[float]],
    timestamps: list[float],
    task: TaskDefinition,
    group_id: str,
    sample_rate: int,
    max_interval_error_fraction: float,
    bandpower_fn: BandpowerFunction,
    trials: list[LabeledFeatureTrial],
    rejected: list[RejectedMarkedTrial],
) -> None:
    _, start, end, _, action = window_spec
    if len(samples) < 2:
        _reject(window_spec, "trial window contains fewer than two samples", rejected)
        return
    data = np.asarray(samples, dtype=np.float64)
    times = np.asarray(timestamps, dtype=np.float64)
    if not np.isfinite(data).all():
        _reject(window_spec, "trial window contains non-finite EEG samples", rejected)
        return
    expected_interval = 1.0 / sample_rate
    allowed_error = expected_interval * max_interval_error_fraction
    intervals = np.diff(times)
    if np.any(np.abs(intervals - expected_interval) > allowed_error):
        _reject(
            window_spec,
            "trial timestamps do not match the declared regular sample rate",
            rejected,
        )
        return
    edge_tolerance = expected_interval * (1.0 + max_interval_error_fraction)
    if times[0] - start > edge_tolerance or end - times[-1] > edge_tolerance:
        _reject(window_spec, "recording does not cover the complete trial window", rejected)
        return
    try:
        features = _extract_features(task, data, sample_rate, bandpower_fn)
    except Exception as error:
        _reject(window_spec, f"task feature extraction failed ({type(error).__name__})", rejected)
        return
    trials.append(LabeledFeatureTrial(group_id, action, features))


def _extract_features(
    task: TaskDefinition,
    data: NDArray[np.float64],
    sample_rate: int,
    bandpower_fn: BandpowerFunction,
) -> dict[str, float]:
    band_names = tuple(name for name, _, _ in BANDS)
    needs_bandpowers = any(
        name in band_names
        or (name.endswith("_variation") and name.removesuffix("_variation") in band_names)
        for name in task.feature_names
    )
    available = dict(extract_time_domain_features(data, task.feature_names, sample_rate))
    if needs_bandpowers:
        if sample_rate < 64:
            raise ValueError("band-power features require a sample rate of at least 64 Hz")
        powers, variations = bandpower_fn(data, sample_rate)
        power_values = np.asarray(powers, dtype=np.float64)
        variation_values = np.asarray(variations, dtype=np.float64)
        if (
            power_values.shape != (len(BANDS),)
            or variation_values.shape != (len(BANDS),)
            or not np.isfinite(power_values).all()
            or not np.isfinite(variation_values).all()
        ):
            raise ValueError("band-power extractor returned invalid values")
        for index, (name, _, _) in enumerate(BANDS):
            available[name] = float(power_values[index])
            available[f"{name}_variation"] = float(variation_values[index])
    if set(available).isdisjoint(task.feature_names):
        raise ValueError("none of the requested task features could be extracted")
    selected = {name: available[name] for name in task.feature_names if name in available}
    if set(selected) != set(task.feature_names) or not all(
        math.isfinite(value) for value in selected.values()
    ):
        raise ValueError("one or more requested task features are unavailable or non-finite")
    return selected


def _reject(
    window_spec: tuple[int, float, float, str, str],
    reason: str,
    rejected: list[RejectedMarkedTrial],
) -> None:
    row_number, _, _, marker_label, _ = window_spec
    rejected.append(RejectedMarkedTrial(row_number, marker_label, reason))


def _finite_real(value: object) -> bool:
    return isinstance(value, Real) and not isinstance(value, bool) and math.isfinite(float(value))
