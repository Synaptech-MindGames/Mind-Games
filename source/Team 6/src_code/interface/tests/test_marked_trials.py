from __future__ import annotations

import csv
import math
from collections.abc import Mapping, Sequence

import numpy as np
import pytest

from mindgames_interface.actions import TaskActionPipeline, TaskDefinition
from mindgames_interface.marked_trials import extract_marked_feature_trials
from mindgames_interface.models import EegSnapshot
from mindgames_interface.training import TaskModelCandidate, select_task_candidate


def _task(feature_names: tuple[str, ...] = ("ch0.peak_to_peak",)) -> TaskDefinition:
    return TaskDefinition(
        task_id="marked-demo",
        feature_names=feature_names,
        action_labels=frozenset({"left", "right"}),
        confidence_threshold=0.8,
        minimum_validation_accuracy=0.75,
        maximum_latency_ms=100.0,
        maximum_peak_memory_bytes=4096,
    )


def _write_pair(tmp_path, timestamps, samples, events):
    raw_path = tmp_path / "session.csv"
    event_path = tmp_path / "session.events.csv"
    with raw_path.open("w", newline="", encoding="utf-8") as raw_file:
        writer = csv.writer(raw_file)
        writer.writerow(("timestamp", "ch0"))
        writer.writerows(
            (timestamp, sample)
            for timestamp, sample in zip(timestamps, samples, strict=True)
        )
    with event_path.open("w", newline="", encoding="utf-8") as event_file:
        writer = csv.writer(event_file)
        writer.writerow(("timestamp", "label"))
        writer.writerows(events)
    return raw_path, event_path


def test_extracts_only_requested_features_with_explicit_mapping_and_group(tmp_path) -> None:
    timestamps = np.arange(20, dtype=float) / 10
    samples = np.zeros(20)
    samples[:5] = [0.0, 1.0, 0.0, 1.0, 0.0]
    samples[10:15] = [0.0, 2.0, 0.0, 2.0, 0.0]
    raw_path, event_path = _write_pair(
        tmp_path,
        timestamps,
        samples,
        [(0.0, "cue_left"), (0.5, "rest"), (1.0, "cue_right")],
    )
    before = (raw_path.read_bytes(), event_path.read_bytes())

    report = extract_marked_feature_trials(
        raw_path,
        event_path,
        _task(),
        group_id="participant-session-a",
        marker_to_action={" cue_left ": "left", "cue_right": "right"},
        sample_rate=10,
        window_start_offset_seconds=0.0,
        window_end_offset_seconds=0.5,
        bandpower_fn=lambda *_: pytest.fail("unrequested band powers were computed"),
    )

    assert report.ignored_marker_count == 1
    assert report.rejected == ()
    assert [(trial.group_id, trial.label) for trial in report.trials] == [
        ("participant-session-a", "left"),
        ("participant-session-a", "right"),
    ]
    assert [trial.features for trial in report.trials] == [
        {"ch0.peak_to_peak": 1.0},
        {"ch0.peak_to_peak": 2.0},
    ]
    assert raw_path.read_bytes() == before[0]
    assert event_path.read_bytes() == before[1]


def test_extracts_requested_band_features_with_injected_dsp(tmp_path) -> None:
    sample_rate = 64
    timestamps = np.arange(sample_rate, dtype=float) / sample_rate
    raw_path, event_path = _write_pair(
        tmp_path,
        timestamps,
        np.sin(2 * np.pi * 8 * timestamps),
        [(0.0, "cue_left")],
    )
    calls = []

    def bandpower(window, rate):
        calls.append((window.shape, rate))
        return np.array([0.2, 0.5, 0.3]), np.array([0.1, 0.2, 0.3])

    report = extract_marked_feature_trials(
        raw_path,
        event_path,
        _task(("alpha", "beta_variation")),
        group_id="session-a",
        marker_to_action={"cue_left": "left"},
        sample_rate=sample_rate,
        window_start_offset_seconds=0.0,
        window_end_offset_seconds=1.0,
        bandpower_fn=bandpower,
    )

    assert calls == [((sample_rate, 1), sample_rate)]
    assert report.trials[0].features == {"alpha": 0.5, "beta_variation": 0.3}


def test_incomplete_irregular_and_nonfinite_windows_are_rejected_per_marker(tmp_path) -> None:
    timestamps = np.array([0.0, 0.1, 0.2, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9])
    samples = np.array([0.0, 1.0, 0.0, 1.0, 0.0, np.nan, 0.0, 1.0, 0.0])
    raw_path, event_path = _write_pair(
        tmp_path,
        timestamps,
        samples,
        [(0.0, "cue_left"), (0.5, "cue_right"), (1.0, "cue_left")],
    )

    report = extract_marked_feature_trials(
        raw_path,
        event_path,
        _task(),
        group_id="session-a",
        marker_to_action={"cue_left": "left", "cue_right": "right"},
        sample_rate=10,
        window_start_offset_seconds=0.0,
        window_end_offset_seconds=0.5,
    )

    assert report.trials == ()
    assert len(report.rejected) == 3
    assert "regular sample rate" in report.rejected[0].reason
    assert "non-finite" in report.rejected[1].reason
    assert report.rejected[2].marker_label == "cue_left"


def test_rejects_malformed_sidecar_headers_and_nonmonotonic_raw_timestamps(tmp_path) -> None:
    raw_path, event_path = _write_pair(
        tmp_path,
        [0.0, 0.1, 0.2],
        [0.0, 1.0, 0.0],
        [(0.0, "cue_left")],
    )
    event_path.write_text("time,label\n0,cue_left\n", encoding="utf-8")
    arguments = {
        "group_id": "session-a",
        "marker_to_action": {"cue_left": "left"},
        "sample_rate": 10,
        "window_start_offset_seconds": 0.0,
        "window_end_offset_seconds": 0.2,
    }

    with pytest.raises(ValueError, match="event sidecar"):
        extract_marked_feature_trials(raw_path, event_path, _task(), **arguments)

    event_path.write_text("timestamp,label\n0,cue_left\n", encoding="utf-8")
    raw_path.write_text(
        "timestamp,ch0\n0,0\n0.2,1\n0.1,0\n",
        encoding="utf-8",
    )
    with pytest.raises(ValueError, match="strictly increasing"):
        extract_marked_feature_trials(raw_path, event_path, _task(), **arguments)


def test_rejects_overlapping_windows_and_invalid_task_mapping(tmp_path) -> None:
    timestamps = np.arange(20, dtype=float) / 10
    raw_path, event_path = _write_pair(
        tmp_path,
        timestamps,
        np.zeros(20),
        [(0.0, "cue_left"), (0.25, "cue_right")],
    )
    arguments = {
        "group_id": "session-a",
        "marker_to_action": {"cue_left": "left", "cue_right": "right"},
        "sample_rate": 10,
        "window_start_offset_seconds": 0.0,
        "window_end_offset_seconds": 0.5,
    }

    with pytest.raises(ValueError, match="windows overlap"):
        extract_marked_feature_trials(raw_path, event_path, _task(), **arguments)
    with pytest.raises(ValueError, match="task action labels"):
        extract_marked_feature_trials(
            raw_path,
            event_path,
            _task(),
            **{**arguments, "marker_to_action": {"cue_left": "focus"}},
        )


def test_requires_explicit_held_out_group_id(tmp_path) -> None:
    raw_path, event_path = _write_pair(
        tmp_path,
        [0.0, 0.1, 0.2],
        [0.0, 1.0, 0.0],
        [(0.0, "cue_left")],
    )

    with pytest.raises(ValueError, match="held-out group id"):
        extract_marked_feature_trials(
            raw_path,
            event_path,
            _task(),
            group_id=" ",
            marker_to_action={"cue_left": "left"},
            sample_rate=10,
            window_start_offset_seconds=0.0,
            window_end_offset_seconds=0.2,
        )


def test_synthetic_markers_to_model_still_abstains_at_runtime_quality_gate(tmp_path) -> None:
    task = _task()
    trials = []
    timestamps = np.arange(20, dtype=float) / 10
    for group_id in ("session-a", "session-b", "session-c"):
        group_dir = tmp_path / group_id
        group_dir.mkdir()
        samples = np.zeros(20)
        samples[:5] = [0.0, 0.25, 0.5, 0.25, 0.0]
        samples[10:15] = [0.0, 0.75, 1.5, 0.75, 0.0]
        raw_path, event_path = _write_pair(
            group_dir,
            timestamps,
            samples,
            [(0.0, "cue_left"), (1.0, "cue_right")],
        )
        report = extract_marked_feature_trials(
            raw_path,
            event_path,
            task,
            group_id=group_id,
            marker_to_action={"cue_left": "left", "cue_right": "right"},
            sample_rate=10,
            window_start_offset_seconds=0.0,
            window_end_offset_seconds=0.5,
        )
        assert report.rejected == ()
        trials.extend(report.trials)

    estimators = []

    class MeanDistanceEstimator:
        def __init__(self) -> None:
            self.centers: dict[str, float] = {}
            self.prediction_calls = 0

        def fit(self, rows: Sequence[Mapping[str, float]], labels: Sequence[str]) -> None:
            assert rows
            assert all(set(row) == {"ch0.peak_to_peak"} for row in rows)
            self.centers = {
                label: sum(
                    row["ch0.peak_to_peak"]
                    for row, target in zip(rows, labels, strict=True)
                    if target == label
                )
                / labels.count(label)
                for label in set(labels)
            }

        def predict_probabilities(self, features: Mapping[str, float]) -> Mapping[str, float]:
            self.prediction_calls += 1
            scores = {
                label: math.exp(-10 * abs(features["ch0.peak_to_peak"] - center))
                for label, center in self.centers.items()
            }
            total = sum(scores.values())
            return {label: score / total for label, score in scores.items()}

    def factory() -> MeanDistanceEstimator:
        estimator = MeanDistanceEstimator()
        estimators.append(estimator)
        return estimator

    selected, reports = select_task_candidate(
        task,
        trials,
        (TaskModelCandidate("synthetic", factory),),
        externally_measured_peak_memory_bytes={"synthetic": 512},
    )

    assert selected is not None
    assert reports[0].accuracy == 1.0
    assert reports[0].evidence is not None
    assert reports[0].evidence.held_out_groups == 3
    snapshot = EegSnapshot(
        source_name="synthetic-csv",
        timestamp=1.0,
        sample_count=5,
        sample_rate=10,
        channel_values=(0.0,),
        waveform=(0.0,),
        quality="finite_samples_only",
        task_features=(("ch0.peak_to_peak", 0.5),),
    )
    decision = TaskActionPipeline().decide(snapshot, task, selected)
    assert decision.action == "noop"
    assert decision.reason == "Signal quality is not verified"
    assert estimators[-1].prediction_calls == 0
