"""Offline group-held-out training for task-specific classifier candidates."""

from __future__ import annotations

import math
from collections.abc import Callable, Mapping, Sequence
from dataclasses import dataclass, replace
from numbers import Real
from time import perf_counter
from typing import Protocol

from .actions import TaskDefinition, TaskValidationEvidence


class TrainableCandidate(Protocol):
    """Estimator contract; fit-local preprocessing must not see held-out rows."""

    def fit(self, rows: Sequence[Mapping[str, float]], labels: Sequence[str]) -> None: ...

    def predict_probabilities(self, features: Mapping[str, float]) -> Mapping[str, float]: ...


@dataclass(frozen=True, slots=True)
class LabeledFeatureTrial:
    """One consented, already-extracted trial; this module neither acquires nor stores raw data."""

    group_id: str
    label: str
    features: Mapping[str, float]


@dataclass(frozen=True, slots=True)
class TaskModelCandidate:
    """Fresh fold estimator factory; include all learned preprocessing inside `fit`."""

    candidate_id: str
    factory: Callable[[], TrainableCandidate]

    def __post_init__(self) -> None:
        if not isinstance(self.candidate_id, str) or not self.candidate_id.strip():
            raise ValueError("candidate_id must not be empty")
        if not callable(self.factory):
            raise ValueError("candidate factory must be callable")


@dataclass(frozen=True, slots=True)
class CandidateBenchmark:
    """Group-held-out candidate metrics; missing memory evidence cannot qualify."""

    candidate_id: str
    accuracy: float | None
    minimum_group_accuracy: float | None
    maximum_latency_ms: float | None
    measured_peak_memory_bytes: int | None
    evidence: TaskValidationEvidence | None
    error: str = ""

    def qualifies_for(self, task: TaskDefinition) -> bool:
        return (
            self.evidence is not None
            and not self.error
            and self.evidence.qualifies(task)
        )


@dataclass(slots=True)
class FittedTaskModel:
    """Selected task classifier fitted on all supplied trials after grouped evaluation."""

    candidate_id: str
    task_id: str
    feature_names: tuple[str, ...]
    validation: TaskValidationEvidence
    _estimator: TrainableCandidate

    def predict_probabilities(self, features: Mapping[str, float]) -> Mapping[str, float]:
        if set(features) != set(self.feature_names):
            raise ValueError("runtime feature names do not match the fitted task model")
        return self._estimator.predict_probabilities(features)


def benchmark_task_candidates(
    task: TaskDefinition,
    trials: Sequence[LabeledFeatureTrial],
    candidates: Sequence[TaskModelCandidate],
    *,
    externally_measured_peak_memory_bytes: Mapping[str, int] | None = None,
) -> tuple[CandidateBenchmark, ...]:
    """Evaluate candidates with leave-one-group-out folds; never persist trial data.

    Peak process memory must be measured externally for each candidate across the fit and
    inference workload (including a final refit when selecting). Without that measurement,
    numerical reports are returned but no `TaskValidationEvidence` is created, so the candidate
    cannot be selected for actions.
    """
    records, groups = _prepare_trials(task, trials)
    if not candidates:
        raise ValueError("at least one task candidate is required")
    candidate_ids = [candidate.candidate_id for candidate in candidates]
    if len(set(candidate_ids)) != len(candidate_ids):
        raise ValueError("candidate ids must be unique")

    memory_measurements = (
        externally_measured_peak_memory_bytes
        if externally_measured_peak_memory_bytes is not None
        else {}
    )
    if not isinstance(memory_measurements, Mapping):
        raise ValueError("peak memory measurements must be a candidate-to-bytes mapping")
    if set(memory_measurements) - set(candidate_ids):
        raise ValueError("peak memory measurements contain an unknown candidate id")
    for candidate_id, memory_bytes in memory_measurements.items():
        if (
            isinstance(memory_bytes, bool)
            or not isinstance(memory_bytes, int)
            or memory_bytes <= 0
        ):
            raise ValueError(f"peak memory measurement for {candidate_id!r} must be positive")

    reports: list[CandidateBenchmark] = []
    for candidate in candidates:
        memory_bytes = memory_measurements.get(candidate.candidate_id)
        group_accuracies: list[float] = []
        maximum_latency_ms = 0.0
        try:
            for held_out_group in groups:
                training = [row for row in records if row[0] != held_out_group]
                testing = [row for row in records if row[0] == held_out_group]
                estimator = candidate.factory()
                estimator.fit(
                    [row[2] for row in training],
                    [row[1] for row in training],
                )
                correct = 0
                for _, expected_label, features in testing:
                    started = perf_counter()
                    probabilities = estimator.predict_probabilities(features)
                    maximum_latency_ms = max(
                        maximum_latency_ms, (perf_counter() - started) * 1000.0
                    )
                    predicted_label = _predicted_label(probabilities, task.action_labels)
                    correct += predicted_label == expected_label
                group_accuracies.append(correct / len(testing))
        except Exception as error:
            reports.append(
                CandidateBenchmark(
                    candidate_id=candidate.candidate_id,
                    accuracy=None,
                    minimum_group_accuracy=None,
                    maximum_latency_ms=None,
                    measured_peak_memory_bytes=memory_bytes,
                    evidence=None,
                    error=f"grouped evaluation failed ({type(error).__name__})",
                )
            )
            continue

        accuracy = sum(group_accuracies) / len(group_accuracies)
        evidence = (
            TaskValidationEvidence(
                accuracy=accuracy,
                latency_ms=maximum_latency_ms,
                peak_memory_bytes=memory_bytes,
                split_strategy="leave-one-group-out",
                held_out_groups=len(groups),
                held_out_trials=len(records),
            )
            if memory_bytes is not None
            else None
        )
        reports.append(
            CandidateBenchmark(
                candidate_id=candidate.candidate_id,
                accuracy=accuracy,
                minimum_group_accuracy=min(group_accuracies),
                maximum_latency_ms=maximum_latency_ms,
                measured_peak_memory_bytes=memory_bytes,
                evidence=evidence,
            )
        )
    return tuple(reports)


def select_task_candidate(
    task: TaskDefinition,
    trials: Sequence[LabeledFeatureTrial],
    candidates: Sequence[TaskModelCandidate],
    *,
    externally_measured_peak_memory_bytes: Mapping[str, int] | None = None,
) -> tuple[FittedTaskModel | None, tuple[CandidateBenchmark, ...]]:
    """Return the best qualifying task candidate, or no model when evidence is incomplete."""
    records, _ = _prepare_trials(task, trials)
    reports = benchmark_task_candidates(
        task,
        trials,
        candidates,
        externally_measured_peak_memory_bytes=externally_measured_peak_memory_bytes,
    )
    qualified = [report for report in reports if report.qualifies_for(task)]
    if not qualified:
        return None, reports

    selected = min(
        qualified,
        key=lambda report: (
            -float(report.accuracy),
            float(report.maximum_latency_ms),
            int(report.measured_peak_memory_bytes),
            report.candidate_id,
        ),
    )
    candidate = next(item for item in candidates if item.candidate_id == selected.candidate_id)
    try:
        estimator = candidate.factory()
        estimator.fit(
            [row[2] for row in records],
            [row[1] for row in records],
        )
    except Exception as error:
        failed = replace(
            selected,
            evidence=None,
            error=f"final fit failed ({type(error).__name__})",
        )
        return None, tuple(failed if report is selected else report for report in reports)

    assert selected.evidence is not None
    return (
        FittedTaskModel(
            candidate_id=selected.candidate_id,
            task_id=task.task_id,
            feature_names=task.feature_names,
            validation=selected.evidence,
            _estimator=estimator,
        ),
        reports,
    )


def _prepare_trials(
    task: TaskDefinition,
    trials: Sequence[LabeledFeatureTrial],
) -> tuple[tuple[tuple[str, str, dict[str, float]], ...], tuple[str, ...]]:
    if not trials:
        raise ValueError("labeled task trials are required")

    records: list[tuple[str, str, dict[str, float]]] = []
    group_order: list[str] = []
    observed_labels: set[str] = set()
    for trial in trials:
        if not isinstance(trial, LabeledFeatureTrial):
            raise ValueError("trials must use the LabeledFeatureTrial contract")
        if not isinstance(trial.group_id, str) or not trial.group_id.strip():
            raise ValueError("each trial requires a non-empty held-out group id")
        group_id = trial.group_id.strip()
        if not isinstance(trial.label, str) or trial.label not in task.action_labels:
            raise ValueError("trial labels must match the task action labels")
        if not isinstance(trial.features, Mapping):
            raise ValueError("trial features must be a mapping")
        selected_features: dict[str, float] = {}
        for name in task.feature_names:
            value = trial.features.get(name)
            if (
                not isinstance(value, Real)
                or isinstance(value, bool)
                or not math.isfinite(float(value))
            ):
                raise ValueError(f"trial is missing a finite task feature {name!r}")
            selected_features[name] = float(value)
        records.append((group_id, trial.label, selected_features))
        observed_labels.add(trial.label)
        if group_id not in group_order:
            group_order.append(group_id)

    if observed_labels != task.action_labels:
        raise ValueError("trials must contain every action label configured for the task")
    if len(group_order) < task.minimum_held_out_groups:
        raise ValueError("trials do not meet the task's minimum held-out group count")
    for held_out_group in group_order:
        training_labels = {
            label for group_id, label, _ in records if group_id != held_out_group
        }
        if training_labels != task.action_labels:
            raise ValueError("every training fold must contain every task action label")
    return tuple(records), tuple(group_order)


def _predicted_label(
    probabilities: Mapping[str, float], action_labels: frozenset[str]
) -> str | None:
    if not isinstance(probabilities, Mapping) or set(probabilities) != action_labels:
        raise ValueError("candidate returned an unexpected action label set")
    normalized: dict[str, float] = {}
    for label, value in probabilities.items():
        if (
            not isinstance(label, str)
            or isinstance(value, bool)
            or not isinstance(value, Real)
            or not math.isfinite(float(value))
            or not 0.0 <= float(value) <= 1.0
        ):
            raise ValueError("candidate returned invalid action probabilities")
        normalized[label] = float(value)
    if not math.isclose(sum(normalized.values()), 1.0, abs_tol=1e-3):
        raise ValueError("candidate probabilities are not normalized")
    ranked = sorted(normalized.items(), key=lambda item: item[1], reverse=True)
    if len(ranked) > 1 and math.isclose(ranked[0][1], ranked[1][1], abs_tol=1e-12):
        return None
    return ranked[0][0]
