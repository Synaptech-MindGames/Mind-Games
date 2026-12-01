from __future__ import annotations

from collections.abc import Mapping
from dataclasses import dataclass, field
from time import sleep

import numpy as np
import pytest
from PySide6.QtCore import QProcess

from mindgames_interface import acquisition as acquisition_module
from mindgames_interface.acquisition import AcquisitionWorker, EegController
from mindgames_interface.actions import (
    ActionDecision,
    TaskActionPipeline,
    TaskDefinition,
    TaskValidationEvidence,
)
from mindgames_interface.game_launcher import GameLauncher
from mindgames_interface.game_protocol import FrameDecoder, encode_frame
from mindgames_interface.models import EegSnapshot, StreamMetadata


@dataclass
class StubClassifier:
    task_id: str = "mindball"
    feature_names: tuple[str, ...] = ("alpha", "beta_variation")
    validation: TaskValidationEvidence | None = TaskValidationEvidence(
        accuracy=0.85,
        latency_ms=8.0,
        peak_memory_bytes=4096,
        split_strategy="leave-one-session-out",
        held_out_groups=3,
        held_out_trials=60,
    )
    probabilities: Mapping[str, float] | None = None
    expected_features: Mapping[str, float] = field(
        default_factory=lambda: {"alpha": 0.6, "beta_variation": 0.1}
    )
    calls: int = 0

    def predict_probabilities(self, features: Mapping[str, float]) -> Mapping[str, float]:
        self.calls += 1
        assert features == self.expected_features
        return self.probabilities or {"left": 0.9, "right": 0.1}


def _task(
    feature_names: tuple[str, ...] = ("alpha", "beta_variation"),
    *,
    minimum_held_out_groups: int = 3,
) -> TaskDefinition:
    return TaskDefinition(
        task_id="mindball",
        feature_names=feature_names,
        action_labels=frozenset({"left", "right"}),
        confidence_threshold=0.8,
        minimum_validation_accuracy=0.75,
        maximum_latency_ms=20.0,
        maximum_peak_memory_bytes=8192,
        minimum_held_out_groups=minimum_held_out_groups,
    )


def _snapshot(
    *,
    quality: str = "usable",
    task_features: tuple[tuple[str, float], ...] = (),
) -> EegSnapshot:
    return EegSnapshot(
        source_name="replay",
        timestamp=12.5,
        sample_count=800,
        sample_rate=200,
        channel_values=(0.0, 0.1),
        waveform=(0.0, 0.1),
        band_powers=(("alpha", 0.6),),
        band_variation=(("beta", 0.1),),
        quality=quality,
        task_features=task_features,
    )


def test_validated_task_features_emit_action_and_versioned_game_frame() -> None:
    classifier = StubClassifier()
    decision = TaskActionPipeline().decide(_snapshot(), _task(), classifier)

    assert decision == ActionDecision(
        task_id="mindball",
        source_name="replay",
        timestamp=12.5,
        action="left",
        confidence=0.9,
        status="emitted",
    )
    assert classifier.calls == 1
    assert FrameDecoder().feed(encode_frame(decision.to_game_message())) == [
        {
            "version": 1,
            "type": "task_action",
            "task": "mindball",
            "source": "replay",
            "timestamp": 12.5,
            "action": "left",
            "confidence": 0.9,
            "status": "emitted",
            "reason": "",
        }
    ]


def test_action_gate_uses_selected_channel_features() -> None:
    feature_names = ("ch0.demeaned_rms", "ch1.hjorth_activity")
    task = _task(feature_names)
    classifier = StubClassifier(
        feature_names=feature_names,
        expected_features={
            "ch0.demeaned_rms": 0.7,
            "ch1.hjorth_activity": 1.2,
        },
    )
    snapshot = _snapshot(
        task_features=(("ch0.demeaned_rms", 0.7), ("ch1.hjorth_activity", 1.2))
    )

    decision = TaskActionPipeline().decide(snapshot, task, classifier)

    assert decision.action == "left"
    assert classifier.calls == 1


def test_acquisition_worker_action_reaches_running_game(monkeypatch) -> None:
    class ReplaySource:
        pace_replay = False

        def __init__(self) -> None:
            self.finished = False
            self._read = False

        def connect(self) -> StreamMetadata:
            return StreamMetadata("replay", 200, 2)

        def read_chunk(self):
            if not self._read:
                self._read = True
                self.finished = True
                return np.ones((1, 2)), np.array([12.5])
            return np.empty((0, 2)), np.empty(0)

        def close(self) -> None:
            pass

    class FixedProcessor:
        def __init__(self, *_args) -> None:
            pass

        def set_task_feature_names(self, _feature_names) -> None:
            pass

        def consume(self, _samples, _timestamps) -> EegSnapshot:
            return _snapshot()

    class RunningProcess:
        def state(self):
            return QProcess.ProcessState.Running

    class MessageSink:
        def __init__(self) -> None:
            self.messages = []

        def send_message(self, message):
            self.messages.append(message)
            return True

    monkeypatch.setattr(acquisition_module, "EegProcessor", FixedProcessor)
    worker = AcquisitionWorker(ReplaySource)
    worker.configure_task(_task(), StubClassifier())
    controller = EegController()
    launcher = GameLauncher()
    sink = MessageSink()
    launcher._process = RunningProcess()
    launcher._host = sink
    worker.actionReady.connect(controller.actionAvailable)
    controller.actionAvailable.connect(launcher.publish_action)

    worker.run()

    assert sink.messages == [
        {
            "version": 1,
            "type": "task_action",
            "task": "mindball",
            "source": "replay",
            "timestamp": 12.5,
            "action": "left",
            "confidence": 0.9,
            "status": "emitted",
            "reason": "",
        }
    ]


def test_real_processor_features_reach_safe_game_fallback() -> None:
    class ReplaySource:
        pace_replay = False

        def __init__(self) -> None:
            self.finished = False
            self._read = False

        def connect(self) -> StreamMetadata:
            return StreamMetadata("simulated-replay", 4, 2)

        def read_chunk(self):
            if not self._read:
                self._read = True
                self.finished = True
                pattern = np.array([[0.0, 1.0], [1.0, 1.0], [0.0, 1.0], [-1.0, 1.0]])
                return np.tile(pattern, (4, 1)), np.arange(16, dtype=float) / 4
            return np.empty((0, 2)), np.empty(0)

        def close(self) -> None:
            pass

    class RunningProcess:
        def state(self):
            return QProcess.ProcessState.Running

    class MessageSink:
        def __init__(self) -> None:
            self.messages = []

        def send_message(self, message):
            self.messages.append(message)
            return True

    feature_names = ("ch0.demeaned_rms", "ch1.peak_to_peak")
    task = _task(feature_names)
    classifier = StubClassifier(
        feature_names=feature_names,
        expected_features={
            "ch0.demeaned_rms": float(np.sqrt(0.5)),
            "ch1.peak_to_peak": 0.0,
        },
    )
    worker = AcquisitionWorker(ReplaySource)
    worker.configure_task(task, classifier)
    snapshots: list[EegSnapshot] = []
    worker.snapshotReady.connect(snapshots.append)
    controller = EegController()
    launcher = GameLauncher()
    sink = MessageSink()
    launcher._process = RunningProcess()
    launcher._host = sink
    worker.actionReady.connect(controller.actionAvailable)
    controller.actionAvailable.connect(launcher.publish_action)

    worker.run()

    assert len(snapshots) == 1
    assert snapshots[0].quality == "finite_samples_only"
    assert dict(snapshots[0].task_features) == classifier.expected_features
    assert "task_features" not in snapshots[0].to_game_message()
    assert classifier.calls == 0
    assert sink.messages == [
        {
            "version": 1,
            "type": "task_action",
            "task": "mindball",
            "source": "simulated-replay",
            "timestamp": 3.75,
            "action": "noop",
            "confidence": None,
            "status": "abstained",
            "reason": "Signal quality is not verified",
        }
    ]


def test_unknown_signal_quality_abstains_before_prediction() -> None:
    classifier = StubClassifier()
    decision = TaskActionPipeline().decide(
        _snapshot(quality="finite_samples_only"), _task(), classifier
    )

    assert decision.action == "noop"
    assert decision.status == "abstained"
    assert decision.reason == "Signal quality is not verified"
    assert classifier.calls == 0


def test_model_without_held_out_group_validation_abstains() -> None:
    classifier = StubClassifier(
        validation=TaskValidationEvidence(
            accuracy=0.99,
            latency_ms=1.0,
            peak_memory_bytes=1024,
            split_strategy="random-trial-split",
            held_out_groups=1,
            held_out_trials=60,
        )
    )
    decision = TaskActionPipeline().decide(_snapshot(), _task(), classifier)

    assert decision.action == "noop"
    assert "validation" in decision.reason
    assert classifier.calls == 0


def test_single_held_out_group_does_not_qualify_for_default_minimum() -> None:
    classifier = StubClassifier(
        validation=TaskValidationEvidence(
            accuracy=0.99,
            latency_ms=1.0,
            peak_memory_bytes=1024,
            split_strategy="leave-one-session-out",
            held_out_groups=1,
            held_out_trials=60,
        )
    )
    decision = TaskActionPipeline().decide(_snapshot(), _task(), classifier)

    assert decision.action == "noop"
    assert "validation" in decision.reason
    assert classifier.calls == 0


def test_minimum_held_out_groups_is_task_specific_and_cannot_be_one() -> None:
    with pytest.raises(ValueError, match="minimum_held_out_groups"):
        _task(minimum_held_out_groups=1)

    classifier = StubClassifier(
        validation=TaskValidationEvidence(
            accuracy=0.99,
            latency_ms=1.0,
            peak_memory_bytes=1024,
            split_strategy="leave-one-session-out",
            held_out_groups=3,
            held_out_trials=60,
        )
    )
    decision = TaskActionPipeline().decide(
        _snapshot(), _task(minimum_held_out_groups=4), classifier
    )

    assert decision.action == "noop"
    assert "validation" in decision.reason
    assert classifier.calls == 0


def test_task_can_configure_two_held_out_groups_as_its_minimum() -> None:
    classifier = StubClassifier(
        validation=TaskValidationEvidence(
            accuracy=0.99,
            latency_ms=1.0,
            peak_memory_bytes=1024,
            split_strategy="leave-one-session-out",
            held_out_groups=2,
            held_out_trials=60,
        )
    )
    decision = TaskActionPipeline().decide(
        _snapshot(), _task(minimum_held_out_groups=2), classifier
    )

    assert decision.action == "left"
    assert classifier.calls == 1


def test_missing_task_feature_abstains_without_prediction() -> None:
    classifier = StubClassifier(feature_names=("gamma",))
    task = _task(("gamma",))
    decision = TaskActionPipeline().decide(_snapshot(), task, classifier)

    assert decision.action == "noop"
    assert decision.reason == "Required task features are unavailable"
    assert classifier.calls == 0


def test_low_confidence_prediction_abstains_to_neutral_action() -> None:
    classifier = StubClassifier(probabilities={"left": 0.55, "right": 0.45})
    decision = TaskActionPipeline().decide(_snapshot(), _task(), classifier)

    assert decision.action == "noop"
    assert decision.status == "abstained"
    assert decision.confidence == 0.55
    assert "confidence" in decision.reason


def test_inference_exceeding_task_latency_budget_abstains() -> None:
    class SlowClassifier(StubClassifier):
        def predict_probabilities(self, features: Mapping[str, float]) -> Mapping[str, float]:
            self.calls += 1
            sleep(0.01)
            return {"left": 0.9, "right": 0.1}

    task = TaskDefinition(
        task_id="mindball",
        feature_names=("alpha", "beta_variation"),
        action_labels=frozenset({"left", "right"}),
        confidence_threshold=0.8,
        minimum_validation_accuracy=0.75,
        maximum_latency_ms=0.5,
        maximum_peak_memory_bytes=8192,
    )
    classifier = SlowClassifier(
        validation=TaskValidationEvidence(
            accuracy=0.85,
            latency_ms=0.1,
            peak_memory_bytes=4096,
            split_strategy="leave-one-session-out",
            held_out_groups=3,
            held_out_trials=60,
        )
    )
    decision = TaskActionPipeline().decide(_snapshot(), task, classifier)

    assert classifier.calls == 1
    assert decision.action == "noop"
    assert decision.reason == "Classifier exceeded the task latency budget"


def test_absent_classifier_emits_explicit_noop_message() -> None:
    decision = TaskActionPipeline().decide(_snapshot(), _task(), None)

    assert decision.action == "noop"
    assert decision.to_game_message()["status"] == "abstained"
    assert decision.to_game_message()["reason"] == "No task classifier is configured"
