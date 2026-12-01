"""Background acquisition worker and QML-facing EEG controller."""

from __future__ import annotations

import math
import threading
from collections.abc import Callable
from pathlib import Path
from queue import Empty, Full, Queue

from PySide6.QtCore import Property, QObject, QThread, Signal, Slot
from PySide6.QtWidgets import QFileDialog

from .actions import TaskActionPipeline, TaskClassifier, TaskDefinition
from .models import EegSnapshot, StreamMetadata
from .processing import EegProcessor
from .recording import EventMarkerWriter, RawRecordingWriter
from .session_store import SessionStore
from .sources import BrainFlowEegSource, CsvReplaySource, EegSource, LslEegSource


class AcquisitionWorker(QThread):
    metadataReady = Signal(object)
    snapshotReady = Signal(object)
    actionReady = Signal(object)
    statusReady = Signal(str)

    def __init__(self, source_factory: Callable[[], EegSource], parent=None) -> None:
        super().__init__(parent)
        self._source_factory = source_factory
        self._stop_requested = threading.Event()
        self._task_lock = threading.Lock()
        self._task_definition: TaskDefinition | None = None
        self._task_classifier: TaskClassifier | None = None
        self._task_action_pipeline = TaskActionPipeline()
        self._raw_recording_path: Path | None = None
        self._raw_recording_consent = False
        self._event_marker_queue: Queue[tuple[float, str]] = Queue(maxsize=512)
        self._event_marker_lock = threading.Lock()
        self._accept_event_markers = False

    def configure_task(
        self,
        task: TaskDefinition | None,
        classifier: TaskClassifier | None,
    ) -> None:
        if task is None and classifier is not None:
            raise ValueError("a classifier requires an active task definition")
        with self._task_lock:
            self._task_definition = task
            self._task_classifier = classifier

    def configure_raw_recording(
        self,
        path: str | Path | None,
        *,
        consent_confirmed: bool,
    ) -> None:
        if self.isRunning():
            raise RuntimeError("raw recording must be configured before acquisition starts")
        if not isinstance(consent_confirmed, bool):
            raise ValueError("consent_confirmed must be an explicit boolean")
        if consent_confirmed and (path is None or not str(path).strip()):
            raise ValueError("an explicit raw recording destination is required")
        if not consent_confirmed and path is not None:
            raise ValueError("a recording destination requires explicit consent")
        self._raw_recording_path = Path(path) if path is not None else None
        self._raw_recording_consent = consent_confirmed
        with self._event_marker_lock:
            self._accept_event_markers = consent_confirmed

    def queue_event_marker(self, timestamp: float, label: str) -> bool:
        if not self._raw_recording_consent or self._raw_recording_path is None:
            return False
        if isinstance(timestamp, bool):
            return False
        try:
            source_timestamp = float(timestamp)
        except (TypeError, ValueError, OverflowError):
            return False
        normalized_label = " ".join(label.split()) if isinstance(label, str) else ""
        if (
            not math.isfinite(source_timestamp)
            or not normalized_label
            or len(normalized_label) > 120
            or "\x00" in normalized_label
        ):
            return False
        with self._event_marker_lock:
            if not self._accept_event_markers or self._stop_requested.is_set():
                return False
            try:
                self._event_marker_queue.put_nowait((source_timestamp, normalized_label))
            except Full:
                return False
        return True

    def _drain_event_markers(
        self,
        writer: EventMarkerWriter | None,
    ) -> EventMarkerWriter | None:
        while True:
            try:
                timestamp, label = self._event_marker_queue.get_nowait()
            except Empty:
                return writer
            if writer is None:
                if self._raw_recording_path is None:
                    self.statusReady.emit(
                        "Event marker not recorded: no raw recording destination"
                    )
                    continue
                event_path = self._raw_recording_path.with_name(
                    f"{self._raw_recording_path.stem}.events.csv"
                )
                try:
                    writer = EventMarkerWriter(event_path, consent_confirmed=True)
                except Exception as error:
                    self.statusReady.emit(f"Event marker not recorded: {error}")
                    continue
            try:
                writer.write_marker(timestamp, label)
            except Exception as error:
                self.statusReady.emit(f"Event marker not recorded: {error}")

    def request_stop(self) -> None:
        with self._event_marker_lock:
            self._accept_event_markers = False
        self._stop_requested.set()

    def run(self) -> None:
        source: EegSource | None = None
        raw_writer: RawRecordingWriter | None = None
        event_writer: EventMarkerWriter | None = None
        try:
            source = self._source_factory()
            metadata = source.connect()
            if self._raw_recording_consent:
                if self._raw_recording_path is None:
                    raise ValueError("raw recording consent requires a destination")
                raw_writer = RawRecordingWriter(
                    self._raw_recording_path,
                    metadata.channel_count,
                    consent_confirmed=True,
                )
            self.metadataReady.emit(metadata)
            processor = EegProcessor(
                metadata.name,
                metadata.sample_rate,
                metadata.channel_count,
            )
            status = f"Connected · {metadata.name}"
            if raw_writer is not None:
                status += " · recording raw EEG"
            self.statusReady.emit(status)
            while not self._stop_requested.is_set():
                samples, timestamps = source.read_chunk()
                if samples.shape[0] == 0:
                    if getattr(source, "finished", False):
                        self.statusReady.emit("Replay finished")
                        break
                    continue
                if raw_writer is not None:
                    raw_writer.write_chunk(samples, timestamps)
                    event_writer = self._drain_event_markers(event_writer)
                with self._task_lock:
                    task = self._task_definition
                    classifier = self._task_classifier
                processor.set_task_feature_names(task.feature_names if task is not None else ())
                snapshot = processor.consume(samples, timestamps)
                if snapshot is not None:
                    self.snapshotReady.emit(snapshot)
                    if task is not None:
                        try:
                            decision = self._task_action_pipeline.decide(
                                snapshot,
                                task,
                                classifier,
                            )
                        except Exception:
                            decision = self._task_action_pipeline.neutral_decision(
                                snapshot,
                                task,
                                "Task action evaluation failed",
                            )
                        self.actionReady.emit(decision)
                if source.pace_replay and metadata.sample_rate:
                    self._stop_requested.wait(samples.shape[0] / metadata.sample_rate)
        except Exception as error:
            self.statusReady.emit(f"EEG source error: {error}")
        finally:
            with self._event_marker_lock:
                self._accept_event_markers = False
            if raw_writer is not None:
                event_writer = self._drain_event_markers(event_writer)
            if event_writer is not None:
                try:
                    event_writer.close()
                except Exception as error:
                    self.statusReady.emit(f"Event marker sidecar closed with an error: {error}")
            if raw_writer is not None:
                try:
                    raw_writer.close()
                except Exception as error:
                    self.statusReady.emit(f"Raw recording closed with an error: {error}")
            if source is not None:
                try:
                    source.close()
                except Exception as error:
                    self.statusReady.emit(f"Source closed with an error: {error}")
            if self._stop_requested.is_set():
                self.statusReady.emit("Stopped")


class EegController(QObject):
    """QML-facing state. The acquisition loop always runs outside the GUI thread."""

    statusChanged = Signal()
    snapshotChanged = Signal()
    snapshotAvailable = Signal(object)
    actionAvailable = Signal(object)

    def __init__(self, parent: QObject | None = None) -> None:
        super().__init__(parent)
        self._worker: AcquisitionWorker | None = None
        self._status = "Choose a CSV replay or connect to a BrainFlow board or LSL EEG stream"
        self._source_name = "—"
        self._sample_rate: int | None = None
        self._channel_count = 0
        self._sample_count = 0
        self._waveform: list[float] = []
        self._band_powers: dict[str, float] = {}
        self._analysis_status = "No signal"
        self._quality_status = "Not connected"
        self._store: SessionStore | None = None
        self._session_id: str | None = None
        self._task_definition: TaskDefinition | None = None
        self._task_classifier: TaskClassifier | None = None
        self._raw_recording_path: Path | None = None
        self._raw_recording_consent = False
        self._latest_timestamp: float | None = None

    def configure_task(
        self,
        task: TaskDefinition | None,
        classifier: TaskClassifier | None = None,
    ) -> None:
        """Set the active task adapter; absent models produce only neutral decisions."""
        if task is None and classifier is not None:
            raise ValueError("a classifier requires an active task definition")
        self._task_definition = task
        self._task_classifier = classifier
        if self._worker is not None:
            self._worker.configure_task(task, classifier)

    @Property(str, notify=statusChanged)
    def status(self) -> str:
        return self._status

    @Property(str, notify=snapshotChanged)
    def rawRecordingPathText(self) -> str:
        return (
            str(self._raw_recording_path)
            if self._raw_recording_path
            else "No destination selected"
        )

    @Property(bool, notify=snapshotChanged)
    def rawRecordingConsent(self) -> bool:
        return self._raw_recording_consent

    @Property(bool, notify=snapshotChanged)
    def acquisitionRunning(self) -> bool:
        return self._worker is not None and self._worker.isRunning()

    @Property(bool, notify=snapshotChanged)
    def canMarkEvent(self) -> bool:
        return (
            self._raw_recording_consent
            and self._raw_recording_path is not None
            and self._latest_timestamp is not None
            and math.isfinite(self._latest_timestamp)
            and self.acquisitionRunning
        )

    @Property(str, notify=snapshotChanged)
    def sourceName(self) -> str:
        return self._source_name

    @Property(str, notify=snapshotChanged)
    def sampleRateText(self) -> str:
        return f"{self._sample_rate} Hz" if self._sample_rate is not None else "Irregular / unknown"

    @Property(str, notify=snapshotChanged)
    def channelCountText(self) -> str:
        return str(self._channel_count) if self._channel_count else "—"

    @Property(str, notify=snapshotChanged)
    def sampleCountText(self) -> str:
        return f"{self._sample_count:,}"

    @Property("QVariantList", notify=snapshotChanged)
    def waveform(self) -> list[float]:
        return self._waveform

    @Property(str, notify=snapshotChanged)
    def analysisStatus(self) -> str:
        return self._analysis_status

    @Property(str, notify=snapshotChanged)
    def qualityStatus(self) -> str:
        return self._quality_status

    @Property(str, notify=snapshotChanged)
    def thetaText(self) -> str:
        return self._format_band("theta")

    @Property(str, notify=snapshotChanged)
    def alphaText(self) -> str:
        return self._format_band("alpha")

    @Property(str, notify=snapshotChanged)
    def betaText(self) -> str:
        return self._format_band("beta")

    def _format_band(self, name: str) -> str:
        value = self._band_powers.get(name)
        return f"{value:.3f}" if value is not None else "—"

    def _set_status(self, value: str) -> None:
        self._status = value
        self.statusChanged.emit()

    @Slot(str)
    def connectLsl(self, stream_name: str = "") -> None:
        self._start_source(lambda: LslEegSource(stream_name))

    @Slot(str, str)
    def connectBrainFlow(self, board_id: str, serial_port: str = "") -> None:
        try:
            parsed_board_id = int(board_id.strip())
        except (AttributeError, ValueError):
            self._set_status("Enter a valid BrainFlow board ID")
            return
        self._start_source(
            lambda: BrainFlowEegSource(parsed_board_id, serial_port=serial_port)
        )

    @Slot()
    def chooseRawRecordingPath(self) -> None:
        if self.acquisitionRunning:
            self._set_status("Stop acquisition before choosing a raw recording destination")
            return
        path, _ = QFileDialog.getSaveFileName(
            None,
            "Choose a new raw EEG recording file",
            str(Path.home()),
            "CSV files (*.csv)",
        )
        if not path:
            return
        destination = Path(path)
        if not destination.suffix:
            destination = destination.with_suffix(".csv")
        if destination.suffix.casefold() != ".csv":
            self._set_status("Raw EEG recording destinations must use .csv")
            return
        if destination.exists():
            self._set_status("Raw EEG recording never overwrites files; choose a new destination")
            return
        self._raw_recording_path = destination
        self.snapshotChanged.emit()
        self._set_status("Destination selected; raw recording stays off until consent is confirmed")

    @Slot(bool)
    def setRawRecordingConsent(self, confirmed: bool) -> None:
        if self.acquisitionRunning:
            self._set_status("Raw recording consent is fixed for each active session")
            self.snapshotChanged.emit()
            return
        self._raw_recording_consent = confirmed
        self.snapshotChanged.emit()

    @Slot(str)
    def markEvent(self, label: str) -> None:
        normalized_label = " ".join(label.split()) if isinstance(label, str) else ""
        if not normalized_label:
            self._set_status("Enter an event label before marking")
            return
        if len(normalized_label) > 120 or "\x00" in normalized_label:
            self._set_status("Event labels must be at most 120 non-NUL characters")
            return
        worker = self._worker
        timestamp = self._latest_timestamp
        if not self.canMarkEvent or worker is None or timestamp is None:
            self._set_status(
                "Event markers require an active consented recording and source samples"
            )
            return
        if not worker.queue_event_marker(timestamp, normalized_label):
            self._set_status("Event marker could not be queued")
            return
        self._set_status(
            f"Event marker queued at source timestamp {timestamp:.6f}: {normalized_label}"
        )

    @Slot()
    def openReplay(self) -> None:
        path, _ = QFileDialog.getOpenFileName(
            None,
            "Choose EEG recording",
            str(Path.cwd()),
            "CSV recordings (*.csv);;All files (*)",
        )
        if path:
            self.startReplay(path)

    @Slot(str)
    def startReplay(self, path: str) -> None:
        if path:
            self._start_source(lambda: CsvReplaySource(path))

    @Slot()
    def stop(self) -> None:
        worker = self._worker
        if worker is None:
            self._set_status("Stopped")
            return
        worker.request_stop()
        if worker.isRunning() and not worker.wait(2500):
            self._set_status("Stopping EEG source…")
            return
        if self._worker is worker:
            self._finish_session()
            self._worker = None
            self.snapshotChanged.emit()
        self._set_status("Stopped")

    @Slot()
    def shutdown(self) -> None:
        worker = self._worker
        if worker is None:
            return
        worker.request_stop()
        if worker.isRunning():
            worker.wait(6000)
        if self._worker is worker and not worker.isRunning():
            self._finish_session()
            self._worker = None
            self.snapshotChanged.emit()

    def _start_source(self, source_factory: Callable[[], EegSource]) -> None:
        recording_path = self._raw_recording_path
        recording_consent = self._raw_recording_consent
        current_worker = self._worker
        if recording_consent:
            if recording_path is None:
                self._set_status("Choose a new CSV destination before enabling raw recording")
                return
            if current_worker is not None and current_worker.isRunning():
                self._set_status(
                    "Stop the current session before starting a new consented recording"
                )
                return
            if recording_path.exists():
                self._set_status("Raw recording never overwrites files; choose a new destination")
                return
            if not recording_path.parent.is_dir():
                self._set_status("The selected recording folder no longer exists")
                return
        if current_worker is not None:
            if current_worker.isRunning():
                current_worker.request_stop()
                if not current_worker.wait(2500):
                    self._set_status("Current EEG source is still stopping; try again")
                    return
            self._finish_session()
            self._worker = None
        self._raw_recording_path = recording_path
        self._raw_recording_consent = recording_consent
        self._sample_count = 0
        self._latest_timestamp = None
        self._sample_rate = None
        self._channel_count = 0
        self._waveform = []
        self._band_powers = {}
        self._analysis_status = "Waiting for source"
        self._quality_status = "Not connected"
        worker = AcquisitionWorker(source_factory)
        worker.configure_task(self._task_definition, self._task_classifier)
        worker.configure_raw_recording(
            recording_path if recording_consent else None,
            consent_confirmed=recording_consent,
        )
        self._worker = worker
        worker.metadataReady.connect(self._on_metadata)
        worker.snapshotReady.connect(self._on_snapshot)
        worker.actionReady.connect(self.actionAvailable)
        worker.statusReady.connect(self._on_worker_status)
        worker.finished.connect(self._on_worker_finished)
        self._set_status("Connecting…")
        worker.start()
        self.snapshotChanged.emit()

    @Slot(object)
    def _on_metadata(self, metadata: StreamMetadata) -> None:
        if self.sender() is not self._worker:
            return
        self._source_name = metadata.name
        self._sample_rate = metadata.sample_rate
        self._channel_count = metadata.channel_count
        try:
            self._store = SessionStore()
            self._session_id = self._store.start_session(metadata.name)
        except Exception as error:
            self._set_status(f"Connected · session metadata unavailable: {error}")
        self.snapshotChanged.emit()

    @staticmethod
    def _format_quality_status(snapshot: EegSnapshot) -> str:
        if snapshot.quality == "invalid_samples":
            status = "Invalid numeric samples · chunk discarded"
        else:
            status = "Finite numeric samples · electrode quality not assessed"
        if snapshot.constant_channels:
            channels = ", ".join(f"ch{index}" for index in snapshot.constant_channels)
            status += f" · possible flatline on {channels}"
        return status

    @Slot(object)
    def _on_snapshot(self, snapshot: EegSnapshot) -> None:
        if self.sender() is not self._worker:
            return
        self._sample_count = snapshot.sample_count
        self._latest_timestamp = snapshot.timestamp
        self._waveform = list(snapshot.waveform)
        self._band_powers = dict(snapshot.band_powers)
        self._analysis_status = snapshot.analysis_status
        self._quality_status = self._format_quality_status(snapshot)
        self.snapshotChanged.emit()
        self.snapshotAvailable.emit(snapshot)

    @Slot(str)
    def _on_worker_status(self, status: str) -> None:
        if self.sender() is self._worker:
            self._set_status(status)

    @Slot()
    def _on_worker_finished(self) -> None:
        if self.sender() is self._worker:
            self._finish_session()
            self._worker = None
            self.snapshotChanged.emit()

    def _finish_session(self) -> None:
        if self._store is not None and self._session_id is not None:
            try:
                self._store.end_session(self._session_id)
            except Exception as error:
                self._set_status(f"Could not close session metadata: {error}")
            self._session_id = None
        self._raw_recording_path = None
        self._raw_recording_consent = False
        self._latest_timestamp = None
        self.snapshotChanged.emit()
