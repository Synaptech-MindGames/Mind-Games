from __future__ import annotations

import math
from collections.abc import Mapping, Sequence

import pytest

from mindgames_interface.actions import TaskActionPipeline, TaskDefinition
from mindgames_interface.models import EegSnapshot
from mindgames_interface.training import (
    LabeledFeatureTrial,
    TaskModelCandidate,
    TrainableCandidate,
    benchmark_task_candidates,
    select_task_candidate,
)


def _task() -> TaskDefinition:
    return TaskDefinition(
        task_id="mindball",
        feature_names=("signal", "group_marker"),
        action_labels=frozenset({"left", "right"}),
        confidence_threshold=0.8,
        minimum_validation_accuracy=0.75,
        maximum_latency_ms=1000.0,
        maximum_peak_memory_bytes=4096,
    )


def _trials() -> tuple[LabeledFeatureTrial, ...]:
    trials = []
    for group_index, group_id in enumerate(("session-a", "session-b", "session-c")):
        for signal, label in ((0.0, "left"), (1.0, "right")):
            trials.append(
                LabeledFeatureTrial(
                    group_id=group_id,
                    label=label,
                    features={
                        "signal": signal,
                        "group_marker": float(group_index),
                        "unselected": 99.0,
                    },
                )
            )
    return tuple(trials)


class NearestMeanEstimator:
    def __init__(self, training_markers: list[set[float]]) -> None:
        self.training_markers = training_markers
        self.centers: dict[str, float] = {}
        self.markers: set[float] = set()

    def fit(self, rows: Sequence[Mapping[str, float]], labels: Sequence[str]) -> None:
        assert rows
        assert all(set(row) == {"signal", "group_marker"} for row in rows)
        self.markers = {row["group_marker"] for row in rows}
        self.training_markers.append(self.markers)
        self.centers = {}
        for label in set(labels):
            values = [
                row["signal"]
                for row, target in zip(rows, labels, strict=True)
                if target == label
            ]
            self.centers[label] = sum(values) / len(values)

    def predict_probabilities(self, features: Mapping[str, float]) -> Mapping[str, float]:
        assert features["group_marker"] not in self.markers
        scores = {
            label: math.exp(-abs(features["signal"] - center))
            for label, center in self.centers.items()
        }
        total = sum(scores.values())
        return {label: score / total for label, score in scores.items()}


def _nearest_mean_candidate(training_markers: list[set[float]]) -> TaskModelCandidate:
    return TaskModelCandidate(
        "nearest-mean",
        lambda: NearestMeanEstimator(training_markers),
    )


def test_grouped_benchmark_holds_out_each_group_and_selects_only_task_features() -> None:
    training_markers: list[set[float]] = []
    reports = benchmark_task_candidates(
        _task(),
        _trials(),
        (_nearest_mean_candidate(training_markers),),
        externally_measured_peak_memory_bytes={"nearest-mean": 1024},
    )

    report = reports[0]
    assert report.error == ""
    assert report.accuracy == 1.0
    assert report.minimum_group_accuracy == 1.0
    assert report.measured_peak_memory_bytes == 1024
    assert report.evidence is not None
    assert report.evidence.held_out_groups == 3
    assert report.evidence.held_out_trials == 6
    assert report.evidence.split_strategy == "leave-one-group-out"
    assert report.qualifies_for(_task())
    assert len(training_markers) == 3
    assert all(
        markers == {0.0, 1.0, 2.0} - {index}
        for index, markers in enumerate(training_markers)
    )


def test_missing_external_memory_measurement_fails_closed() -> None:
    candidate = _nearest_mean_candidate([])

    selected, reports = select_task_candidate(_task(), _trials(), (candidate,))

    assert selected is None
    assert reports[0].accuracy == 1.0
    assert reports[0].evidence is None
    assert not reports[0].qualifies_for(_task())


def test_peak_memory_above_task_limit_prevents_candidate_selection() -> None:
    selected, reports = select_task_candidate(
        _task(),
        _trials(),
        (_nearest_mean_candidate([]),),
        externally_measured_peak_memory_bytes={"nearest-mean": 5000},
    )

    assert selected is None
    assert reports[0].evidence is not None
    assert not reports[0].qualifies_for(_task())


def test_selected_model_uses_group_validation_and_still_abstains_on_unverified_quality() -> None:
    training_markers: list[set[float]] = []
    candidate = _nearest_mean_candidate(training_markers)
    selected, reports = select_task_candidate(
        _task(),
        _trials(),
        (candidate,),
        externally_measured_peak_memory_bytes={"nearest-mean": 1024},
    )

    assert selected is not None
    assert selected.candidate_id == "nearest-mean"
    assert selected.validation.qualifies(_task())
    assert reports[0].accuracy == 1.0
    probabilities = selected.predict_probabilities({"signal": 0.0, "group_marker": 99.0})
    assert probabilities["left"] > probabilities["right"]

    snapshot = EegSnapshot(
        source_name="simulated-replay",
        timestamp=1.0,
        sample_count=6,
        sample_rate=4,
        channel_values=(0.0,),
        waveform=(0.0,),
        quality="finite_samples_only",
        task_features=(("signal", 0.0), ("group_marker", 99.0)),
    )
    decision = TaskActionPipeline().decide(snapshot, _task(), selected)

    assert decision.action == "noop"
    assert decision.reason == "Signal quality is not verified"


def test_candidate_below_accuracy_threshold_is_not_selected() -> None:
    class ConstantLeftEstimator:
        def fit(self, _rows, _labels) -> None:
            pass

        def predict_probabilities(self, _features):
            return {"left": 0.9, "right": 0.1}

    candidates = (
        _nearest_mean_candidate([]),
        TaskModelCandidate("constant-left", ConstantLeftEstimator),
    )
    selected, reports = select_task_candidate(
        _task(),
        _trials(),
        candidates,
        externally_measured_peak_memory_bytes={
            "nearest-mean": 1024,
            "constant-left": 1024,
        },
    )

    assert selected is not None
    assert selected.candidate_id == "nearest-mean"
    constant_report = next(report for report in reports if report.candidate_id == "constant-left")
    assert constant_report.accuracy == 0.5
    assert constant_report.evidence is not None
    assert not constant_report.qualifies_for(_task())


def test_final_fit_failure_returns_no_model_or_qualifying_evidence() -> None:
    factory_calls = 0

    def factory() -> TrainableCandidate:
        nonlocal factory_calls
        factory_calls += 1
        if factory_calls > 3:
            raise RuntimeError("final refit failed")
        return NearestMeanEstimator([])

    selected, reports = select_task_candidate(
        _task(),
        _trials(),
        (TaskModelCandidate("final-fit-failure", factory),),
        externally_measured_peak_memory_bytes={"final-fit-failure": 1024},
    )

    assert selected is None
    assert reports[0].error == "final fit failed (RuntimeError)"
    assert reports[0].evidence is None


def test_grouped_evaluation_rejects_too_few_groups_and_missing_train_classes() -> None:
    trials = _trials()
    with pytest.raises(ValueError, match="minimum held-out group"):
        benchmark_task_candidates(_task(), trials[:4], (_nearest_mean_candidate([]),))

    one_class_per_group = tuple(
        LabeledFeatureTrial(
            group_id=group_id,
            label=label,
            features={"signal": signal, "group_marker": float(index)},
        )
        for index, (group_id, label, signal) in enumerate(
            (
                ("session-a", "left", 0.0),
                ("session-b", "left", 0.1),
                ("session-c", "right", 1.0),
            )
        )
    )
    with pytest.raises(ValueError, match="every training fold"):
        benchmark_task_candidates(_task(), one_class_per_group, (_nearest_mean_candidate([]),))


def test_invalid_candidate_probabilities_produce_no_validation_evidence() -> None:
    class InvalidEstimator:
        def fit(self, _rows, _labels) -> None:
            pass

        def predict_probabilities(self, _features):
            return {"left": 0.9, "right": 0.9}

    reports = benchmark_task_candidates(
        _task(),
        _trials(),
        (TaskModelCandidate("invalid", InvalidEstimator),),
        externally_measured_peak_memory_bytes={"invalid": 1024},
    )

    assert reports[0].error.startswith("grouped evaluation failed")
    assert reports[0].evidence is None


def test_unknown_candidate_memory_measurements_are_rejected() -> None:
    with pytest.raises(ValueError, match="unknown candidate"):
        benchmark_task_candidates(
            _task(),
            _trials(),
            (_nearest_mean_candidate([]),),
            externally_measured_peak_memory_bytes={"other": 1024},
        )
