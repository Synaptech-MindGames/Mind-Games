"""Task-specific, validation-gated conversion from features to game actions."""

from __future__ import annotations

import math
from collections.abc import Mapping
from dataclasses import dataclass
from numbers import Real
from time import perf_counter
from typing import Protocol

from .models import EegSnapshot

USABLE_SIGNAL_QUALITY = "usable"


def _finite_real(value: object) -> bool:
    return isinstance(value, Real) and not isinstance(value, bool) and math.isfinite(float(value))


@dataclass(frozen=True, slots=True)
class TaskDefinition:
    """Per-task feature, output, confidence, and validation requirements."""

    task_id: str
    feature_names: tuple[str, ...]
    action_labels: frozenset[str]
    confidence_threshold: float
    minimum_validation_accuracy: float
    maximum_latency_ms: float
    maximum_peak_memory_bytes: int
    minimum_held_out_groups: int = 3

    def __post_init__(self) -> None:
        if not isinstance(self.task_id, str) or not self.task_id.strip():
            raise ValueError("task_id must not be empty")
        if not self.feature_names or any(
            not isinstance(name, str) or not name.strip() for name in self.feature_names
        ):
            raise ValueError("feature_names must contain non-empty names")
        if len(set(self.feature_names)) != len(self.feature_names):
            raise ValueError("feature_names must be unique")
        if not self.action_labels or any(
            not isinstance(label, str) or not label.strip() for label in self.action_labels
        ):
            raise ValueError("action_labels must contain non-empty labels")
        if (
            not _finite_real(self.confidence_threshold)
            or not 0.0 <= self.confidence_threshold <= 1.0
        ):
            raise ValueError("confidence_threshold must be finite and between 0 and 1")
        if (
            not _finite_real(self.minimum_validation_accuracy)
            or not 0.0 <= self.minimum_validation_accuracy <= 1.0
        ):
            raise ValueError("minimum_validation_accuracy must be finite and between 0 and 1")
        if not _finite_real(self.maximum_latency_ms) or self.maximum_latency_ms <= 0:
            raise ValueError("maximum_latency_ms must be finite and positive")
        if (
            isinstance(self.maximum_peak_memory_bytes, bool)
            or not isinstance(self.maximum_peak_memory_bytes, int)
            or self.maximum_peak_memory_bytes <= 0
        ):
            raise ValueError("maximum_peak_memory_bytes must be a positive integer")
        if (
            isinstance(self.minimum_held_out_groups, bool)
            or not isinstance(self.minimum_held_out_groups, int)
            or self.minimum_held_out_groups < 2
        ):
            raise ValueError("minimum_held_out_groups must be an integer of at least 2")


@dataclass(frozen=True, slots=True)
class TaskValidationEvidence:
    """Held-out performance measurements required before a model can emit actions."""

    accuracy: float
    latency_ms: float
    peak_memory_bytes: int
    split_strategy: str
    held_out_groups: int
    held_out_trials: int

    def qualifies(self, task: TaskDefinition) -> bool:
        if (
            not _finite_real(self.accuracy)
            or not _finite_real(self.latency_ms)
            or isinstance(self.peak_memory_bytes, bool)
            or not isinstance(self.peak_memory_bytes, int)
            or isinstance(self.held_out_groups, bool)
            or not isinstance(self.held_out_groups, int)
            or isinstance(self.held_out_trials, bool)
            or not isinstance(self.held_out_trials, int)
            or not isinstance(self.split_strategy, str)
        ):
            return False
        strategy = self.split_strategy.casefold()
        has_group_split = any(token in strategy for token in ("subject", "session", "group"))
        return (
            0.0 <= self.accuracy <= 1.0
            and self.accuracy >= task.minimum_validation_accuracy
            and 0.0 <= self.latency_ms <= task.maximum_latency_ms
            and 0 <= self.peak_memory_bytes <= task.maximum_peak_memory_bytes
            and bool(self.split_strategy.strip())
            and has_group_split
            and self.held_out_groups >= task.minimum_held_out_groups
            and self.held_out_trials > 0
        )


class TaskClassifier(Protocol):
    """A task-specific model adapter; training/evaluation live outside real-time code."""

    task_id: str
    feature_names: tuple[str, ...]
    validation: TaskValidationEvidence | None

    def predict_probabilities(self, features: Mapping[str, float]) -> Mapping[str, float]: ...


@dataclass(frozen=True, slots=True)
class ActionDecision:
    task_id: str
    source_name: str
    timestamp: float
    action: str
    confidence: float | None
    status: str
    reason: str = ""

    def to_game_message(self) -> dict[str, object]:
        """Serialize an action or an explicit neutral fallback for a mini-game."""
        return {
            "version": 1,
            "type": "task_action",
            "task": self.task_id,
            "source": self.source_name,
            "timestamp": self.timestamp,
            "action": self.action,
            "confidence": self.confidence,
            "status": self.status,
            "reason": self.reason,
        }


class TaskActionPipeline:
    """Select configured features and emit only quality- and validation-gated actions."""

    def decide(
        self,
        snapshot: EegSnapshot,
        task: TaskDefinition,
        classifier: TaskClassifier | None,
    ) -> ActionDecision:
        if not _finite_real(snapshot.timestamp):
            return self._abstain(snapshot, task, "Snapshot timestamp is invalid")
        if snapshot.quality != USABLE_SIGNAL_QUALITY:
            return self._abstain(snapshot, task, "Signal quality is not verified")
        if classifier is None:
            return self._abstain(snapshot, task, "No task classifier is configured")
        try:
            task_id = classifier.task_id
            feature_names = classifier.feature_names
            validation = classifier.validation
        except Exception:
            return self._abstain(snapshot, task, "Classifier metadata is unavailable")
        if task_id != task.task_id:
            return self._abstain(snapshot, task, "Classifier is registered for another task")
        if feature_names != task.feature_names:
            return self._abstain(snapshot, task, "Classifier feature definition does not match")
        if not isinstance(validation, TaskValidationEvidence) or not validation.qualifies(task):
            return self._abstain(snapshot, task, "Classifier lacks qualifying held-out validation")

        available = dict(snapshot.band_powers)
        available.update(
            (f"{name}_variation", value) for name, value in snapshot.band_variation
        )
        available.update(snapshot.task_features)
        if any(name not in available for name in task.feature_names):
            return self._abstain(snapshot, task, "Required task features are unavailable")
        try:
            features = {name: float(available[name]) for name in task.feature_names}
        except (TypeError, ValueError, OverflowError):
            return self._abstain(snapshot, task, "Task features are invalid")
        if not all(math.isfinite(value) for value in features.values()):
            return self._abstain(snapshot, task, "Task features contain non-finite values")

        inference_started = perf_counter()
        try:
            probabilities = classifier.predict_probabilities(features)
        except Exception:
            return self._abstain(snapshot, task, "Classifier prediction failed")
        inference_ms = (perf_counter() - inference_started) * 1000.0
        if inference_ms > task.maximum_latency_ms:
            return self._abstain(snapshot, task, "Classifier exceeded the task latency budget")
        if not isinstance(probabilities, Mapping) or not probabilities:
            return self._abstain(snapshot, task, "Classifier returned no action probabilities")
        if set(probabilities) != task.action_labels:
            return self._abstain(snapshot, task, "Classifier returned unexpected action labels")
        if any(
            not isinstance(label, str)
            or not label.strip()
            or not _finite_real(value)
            or not 0.0 <= value <= 1.0
            for label, value in probabilities.items()
        ):
            return self._abstain(snapshot, task, "Classifier returned invalid probabilities")
        normalized = {label: float(value) for label, value in probabilities.items()}
        if not math.isclose(sum(normalized.values()), 1.0, abs_tol=1e-3):
            return self._abstain(snapshot, task, "Classifier probabilities are not normalized")

        ranked = sorted(normalized.items(), key=lambda item: item[1], reverse=True)
        action, confidence = ranked[0]
        if len(ranked) > 1 and math.isclose(confidence, ranked[1][1], abs_tol=1e-12):
            return self._abstain(snapshot, task, "Classifier prediction is ambiguous", confidence)
        if confidence < task.confidence_threshold:
            return self._abstain(
                snapshot, task, "Classifier confidence is below the task threshold", confidence
            )
        return ActionDecision(
            task_id=task.task_id,
            source_name=snapshot.source_name,
            timestamp=float(snapshot.timestamp),
            action=action,
            confidence=confidence,
            status="emitted",
        )

    @staticmethod
    def neutral_decision(
        snapshot: EegSnapshot,
        task: TaskDefinition,
        reason: str = "Task action was suppressed",
    ) -> ActionDecision:
        """Build the neutral fallback when a caller catches an unexpected pipeline error."""
        return TaskActionPipeline._abstain(snapshot, task, reason)

    @staticmethod
    def _abstain(
        snapshot: EegSnapshot,
        task: TaskDefinition,
        reason: str,
        confidence: float | None = None,
    ) -> ActionDecision:
        timestamp = float(snapshot.timestamp) if _finite_real(snapshot.timestamp) else 0.0
        return ActionDecision(
            task_id=task.task_id,
            source_name=snapshot.source_name,
            timestamp=timestamp,
            action="noop",
            confidence=confidence,
            status="abstained",
            reason=reason,
        )
