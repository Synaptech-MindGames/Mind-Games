from __future__ import annotations

import csv
import math
import os
import stat
from pathlib import Path

import numpy as np
import pytest

import mindgames_interface.acquisition as acquisition_module
from mindgames_interface.acquisition import AcquisitionWorker, EegController
from mindgames_interface.models import StreamMetadata
from mindgames_interface.recording import EventMarkerWriter, RawRecordingWriter


def test_writer_requires_explicit_consent_before_creating_file(tmp_path) -> None:
    path = tmp_path / "raw.csv"

    with pytest.raises(PermissionError, match="explicit participant consent"):
        RawRecordingWriter(path, 2, consent_confirmed=False)

    assert not path.exists()


@pytest.mark.skipif(os.name != "posix", reason="POSIX file modes are not available")
def test_writer_creates_restrictive_local_file_permissions(tmp_path) -> None:
    path = tmp_path / "raw.csv"
    writer = RawRecordingWriter(path, 1, consent_confirmed=True)
    writer.close()

    assert stat.S_IMODE(path.stat().st_mode) & 0o077 == 0


def test_writer_preserves_sample_order_values_and_timestamps(tmp_path) -> None:
    path = tmp_path / "raw.csv"
    writer = RawRecordingWriter(path, 2, consent_confirmed=True)
    try:
        writer.write_chunk(
            np.array([[1.25, -2.5], [np.nan, 4.0]]),
            np.array([10.0, 10.25]),
        )
    finally:
        writer.close()
        writer.close()

    with path.open(newline="", encoding="utf-8") as recording:
        rows = list(csv.reader(recording))

    assert rows[0] == ["timestamp", "ch0", "ch1"]
    assert [float(rows[1][0]), float(rows[1][1]), float(rows[1][2])] == [10.0, 1.25, -2.5]
    assert float(rows[2][0]) == 10.25
    assert math.isnan(float(rows[2][1]))
    assert float(rows[2][2]) == 4.0


def test_event_marker_writer_requires_consent_and_normalizes_labels(tmp_path) -> None:
    path = tmp_path / "raw.events.csv"
    with pytest.raises(PermissionError, match="explicit participant consent"):
        EventMarkerWriter(path, consent_confirmed=False)
    assert not path.exists()

    writer = EventMarkerWriter(path, consent_confirmed=True)
    try:
        writer.write_marker(10.25, "  cue_a\n  target  ")
    finally:
        writer.close()

    with path.open(newline="", encoding="utf-8") as sidecar:
        assert list(csv.reader(sidecar)) == [
            ["timestamp", "label"],
            ["10.25", "cue_a target"],
        ]


def test_event_marker_writer_rejects_invalid_values(tmp_path) -> None:
    path = tmp_path / "events.csv"
    writer = EventMarkerWriter(path, consent_confirmed=True)
    try:
        with pytest.raises(ValueError, match="timestamp must be finite"):
            writer.write_marker(float("nan"), "cue_a")
        with pytest.raises(ValueError, match="1 to 120"):
            writer.write_marker(1.0, "  ")
    finally:
        writer.close()

    with path.open(newline="", encoding="utf-8") as sidecar:
        assert list(csv.reader(sidecar)) == [["timestamp", "label"]]


def test_writer_never_overwrites_an_existing_file(tmp_path) -> None:
    path = tmp_path / "raw.csv"
    path.write_text("keep me\n", encoding="utf-8")

    with pytest.raises(FileExistsError):
        RawRecordingWriter(path, 1, consent_confirmed=True)

    assert path.read_text(encoding="utf-8") == "keep me\n"


def test_writer_rejects_mismatched_chunk_without_writing_partial_rows(tmp_path) -> None:
    path = tmp_path / "raw.csv"
    writer = RawRecordingWriter(path, 2, consent_confirmed=True)
    try:
        with pytest.raises(ValueError, match="each raw EEG sample must have a timestamp"):
            writer.write_chunk(np.ones((2, 2)), np.array([1.0]))
    finally:
        writer.close()

    with path.open(newline="", encoding="utf-8") as recording:
        assert list(csv.reader(recording)) == [["timestamp", "ch0", "ch1"]]


class _OneChunkSource:
    pace_replay = False

    def __init__(self) -> None:
        self.finished = False
        self._read = False
        self.samples = np.array([[1.25, -2.5], [3.0, 4.0]])
        self.timestamps = np.array([10.0, 10.25])

    def connect(self) -> StreamMetadata:
        return StreamMetadata("one-chunk-test", 4, 2)

    def read_chunk(self):
        if self._read:
            self.finished = True
            return np.empty((0, 2)), np.empty(0)
        self._read = True
        self.finished = True
        return self.samples, self.timestamps

    def close(self) -> None:
        pass


def test_worker_does_not_record_by_default(monkeypatch) -> None:
    def unexpected_writer(*_args, **_kwargs):
        raise AssertionError("raw recording must remain disabled by default")

    monkeypatch.setattr(acquisition_module, "RawRecordingWriter", unexpected_writer)
    worker = AcquisitionWorker(_OneChunkSource)

    assert not worker.queue_event_marker(10.25, "cue_left")
    worker.run()


def test_worker_records_consented_source_chunk_before_processing(tmp_path, monkeypatch) -> None:
    path = tmp_path / "raw.csv"
    source = _OneChunkSource()

    class MutatingProcessor:
        def __init__(self, *_args) -> None:
            pass

        def set_task_feature_names(self, _names) -> None:
            pass

        def consume(self, samples, _timestamps):
            samples[:] = -99.0
            return None

    monkeypatch.setattr(acquisition_module, "EegProcessor", MutatingProcessor)
    worker = AcquisitionWorker(lambda: source)
    worker.configure_raw_recording(path, consent_confirmed=True)

    worker.run()

    with path.open(newline="", encoding="utf-8") as recording:
        rows = list(csv.reader(recording))
    assert rows == [
        ["timestamp", "ch0", "ch1"],
        ["10.0", "1.25", "-2.5"],
        ["10.25", "3.0", "4.0"],
    ]
    assert source.samples.tolist() == [[-99.0, -99.0], [-99.0, -99.0]]


def test_worker_queues_event_markers_to_separate_sidecar(tmp_path) -> None:
    raw_path = tmp_path / "session.csv"
    worker = AcquisitionWorker(_OneChunkSource)
    worker.configure_raw_recording(raw_path, consent_confirmed=True)

    assert worker.queue_event_marker(10.25, " cue_left ")
    worker.run()

    with raw_path.open(newline="", encoding="utf-8") as raw_file:
        raw_rows = list(csv.reader(raw_file))
    event_path = tmp_path / "session.events.csv"
    with event_path.open(newline="", encoding="utf-8") as sidecar:
        event_rows = list(csv.reader(sidecar))
    assert raw_rows[0] == ["timestamp", "ch0", "ch1"]
    assert event_rows == [["timestamp", "label"], ["10.25", "cue_left"]]


def test_worker_reports_marker_collision_without_changing_existing_sidecar(tmp_path) -> None:
    raw_path = tmp_path / "session.csv"
    sidecar_path = tmp_path / "session.events.csv"
    sidecar_path.write_text("existing marker data\n", encoding="utf-8")
    worker = AcquisitionWorker(_OneChunkSource)
    worker.configure_raw_recording(raw_path, consent_confirmed=True)
    worker.queue_event_marker(10.25, "cue_left")
    statuses: list[str] = []
    worker.statusReady.connect(statuses.append)

    worker.run()

    with raw_path.open(newline="", encoding="utf-8") as raw_file:
        raw_rows = list(csv.reader(raw_file))
    assert raw_rows[1:] == [["10.0", "1.25", "-2.5"], ["10.25", "3.0", "4.0"]]
    assert sidecar_path.read_text(encoding="utf-8") == "existing marker data\n"
    assert any(status.startswith("Event marker not recorded:") for status in statuses)


def test_worker_rejects_new_event_markers_after_stop(tmp_path) -> None:
    worker = AcquisitionWorker(_OneChunkSource)
    worker.configure_raw_recording(tmp_path / "session.csv", consent_confirmed=True)
    assert worker.queue_event_marker(10.25, "cue_left")

    worker.request_stop()

    assert not worker.queue_event_marker(10.5, "cue_right")


def test_worker_bounds_pending_event_marker_queue(tmp_path) -> None:
    worker = AcquisitionWorker(_OneChunkSource)
    worker.configure_raw_recording(tmp_path / "session.csv", consent_confirmed=True)

    assert all(worker.queue_event_marker(float(index), "cue") for index in range(512))
    assert not worker.queue_event_marker(512.0, "queue_full")


def test_worker_rejects_destination_without_consent(tmp_path) -> None:
    worker = AcquisitionWorker(_OneChunkSource)

    with pytest.raises(ValueError, match="destination requires explicit consent"):
        worker.configure_raw_recording(
            tmp_path / "raw.csv",
            consent_confirmed=False,
        )


def test_worker_stops_instead_of_silently_skipping_requested_recording(tmp_path) -> None:
    path = tmp_path / "raw.csv"
    path.write_text("existing data\n", encoding="utf-8")
    source = _OneChunkSource()
    worker = AcquisitionWorker(lambda: source)
    worker.configure_raw_recording(path, consent_confirmed=True)
    statuses: list[str] = []
    worker.statusReady.connect(statuses.append)

    worker.run()

    assert not source._read
    assert path.read_text(encoding="utf-8") == "existing data\n"
    assert any(status.startswith("EEG source error:") for status in statuses)


def test_controller_queues_marker_at_latest_source_timestamp() -> None:
    class RunningWorker:
        def __init__(self) -> None:
            self.markers = []

        def isRunning(self) -> bool:
            return True

        def queue_event_marker(self, timestamp: float, label: str) -> bool:
            self.markers.append((timestamp, label))
            return True

    controller = EegController()
    worker = RunningWorker()
    controller._worker = worker
    controller._raw_recording_consent = True
    controller._raw_recording_path = Path("session.csv")
    controller._latest_timestamp = 10.25

    assert controller.canMarkEvent is True
    controller.markEvent("  cue_left\n")

    assert worker.markers == [(10.25, "cue_left")]
    assert "10.250000" in controller.status


def test_controller_wont_connect_for_recording_without_a_destination() -> None:
    controller = EegController()
    controller.setRawRecordingConsent(True)

    controller.startReplay("unused-replay.csv")

    assert controller.rawRecordingConsent is True
    assert controller.acquisitionRunning is False
    assert controller.status == "Choose a new CSV destination before enabling raw recording"
