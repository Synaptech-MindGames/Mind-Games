"""Replay and LSL EEG sources, deliberately independent of the UI."""

from __future__ import annotations

import csv
import math
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Protocol

import numpy as np
from numpy.typing import NDArray

from .models import StreamMetadata


class EegSourceError(RuntimeError):
    """Raised when an EEG source cannot be opened or read safely."""


class EegSource(Protocol):
    metadata: StreamMetadata
    pace_replay: bool

    def connect(self) -> StreamMetadata: ...

    def read_chunk(self) -> tuple[NDArray[np.float64], NDArray[np.float64]]: ...

    def close(self) -> None: ...


class CsvReplaySource:
    """Read numeric CSV rows with 16 channels, optionally preceded by a sample index."""

    pace_replay = True

    def __init__(
        self,
        path: str | Path,
        *,
        sample_rate: int = 125,
        chunk_size: int = 32,
    ) -> None:
        self.path = Path(path).expanduser().resolve()
        if sample_rate <= 0:
            raise ValueError("sample_rate must be positive")
        if chunk_size <= 0:
            raise ValueError("chunk_size must be positive")
        self.sample_rate = sample_rate
        self.chunk_size = chunk_size
        self.metadata = StreamMetadata(self.path.name, sample_rate, 0)
        self.finished = False
        self._file = None
        self._reader: Iterator[list[str]] | None = None
        self._pending: tuple[float, list[float]] | None = None
        self._sample_index = 0
        self._last_read = 0.0

    def connect(self) -> StreamMetadata:
        if not self.path.is_file():
            raise EegSourceError(f"CSV file does not exist: {self.path}")
        self._file = self.path.open("r", encoding="utf-8-sig", newline="")
        self._reader = iter(csv.reader(self._file))
        for row in self._reader:
            if not row or not any(cell.strip() for cell in row):
                continue
            try:
                self._pending = self._parse_row(row)
            except ValueError:
                # A single non-numeric header row is permitted.
                continue
            break
        if self._pending is None:
            self.close()
            raise EegSourceError("CSV contains no numeric EEG samples")
        self.metadata = StreamMetadata(
            self.path.name, self.sample_rate, len(self._pending[1])
        )
        self._last_read = time.monotonic()
        return self.metadata

    def _parse_row(self, row: list[str]) -> tuple[float, list[float]]:
        if len(row) == 17:
            sample_index = float(row[0])
            values = [float(value) for value in row[1:]]
            timestamp = sample_index / self.sample_rate
        elif len(row) == 16:
            values = [float(value) for value in row]
            timestamp = self._sample_index / self.sample_rate
        else:
            raise ValueError(f"expected 16 or 17 columns, got {len(row)}")
        if not all(math.isfinite(value) for value in values) or not math.isfinite(timestamp):
            raise ValueError("sample contains non-finite values")
        if self.metadata.channel_count and len(values) != self.metadata.channel_count:
            raise ValueError("channel count changed within the CSV")
        self._sample_index += 1
        return timestamp, values

    def read_chunk(self) -> tuple[NDArray[np.float64], NDArray[np.float64]]:
        if self._reader is None or self._file is None:
            raise EegSourceError("connect() must be called before read_chunk()")
        if self.finished:
            return np.empty((0, self.metadata.channel_count)), np.empty((0,))

        rows: list[list[float]] = []
        timestamps: list[float] = []
        if self._pending is not None:
            timestamp, values = self._pending
            rows.append(values)
            timestamps.append(timestamp)
            self._pending = None

        while len(rows) < self.chunk_size:
            try:
                row = next(self._reader)
            except StopIteration:
                self.finished = True
                break
            if not row or not any(cell.strip() for cell in row):
                continue
            try:
                timestamp, values = self._parse_row(row)
            except ValueError as error:
                message = f"Invalid EEG row near sample {self._sample_index}: {error}"
                raise EegSourceError(message) from error
            rows.append(values)
            timestamps.append(timestamp)

        if not rows:
            return np.empty((0, self.metadata.channel_count)), np.empty((0,))
        data = np.asarray(rows, dtype=np.float64)
        times = np.asarray(timestamps, dtype=np.float64)
        self._last_read = time.monotonic()
        return data, times

    def close(self) -> None:
        if self._file is not None:
            self._file.close()
        self._file = None
        self._reader = None


class LslEegSource:
    """Connect to one LSL stream whose content type is ``EEG``."""

    pace_replay = False

    def __init__(self, stream_name: str = "", *, timeout: float = 5.0) -> None:
        self.stream_name = stream_name.strip()
        self.timeout = timeout
        self.metadata = StreamMetadata("LSL EEG", None, 0)
        self._inlet = None

    def connect(self) -> StreamMetadata:
        try:
            from pylsl import StreamInlet, proc_clocksync, resolve_byprop
        except ImportError as error:
            raise EegSourceError("pylsl is missing; install the interface dependencies") from error

        streams = resolve_byprop("type", "EEG", timeout=self.timeout)
        if self.stream_name:
            streams = [stream for stream in streams if stream.name() == self.stream_name]
        if not streams:
            qualifier = f" named {self.stream_name!r}" if self.stream_name else ""
            raise EegSourceError(f"No LSL EEG stream{qualifier} was found")
        if len(streams) > 1:
            names = ", ".join(sorted(stream.name() for stream in streams))
            raise EegSourceError(f"Multiple LSL EEG streams found ({names}); enter an exact name")

        info = streams[0]
        channel_count = int(info.channel_count())
        rate = float(info.nominal_srate())
        sample_rate = int(round(rate)) if rate > 0 and abs(rate - round(rate)) < 0.01 else None
        if channel_count <= 0:
            raise EegSourceError("The selected LSL stream reports no channels")
        self._inlet = StreamInlet(
            info,
            max_buflen=2,
            max_chunklen=128,
            recover=True,
            processing_flags=proc_clocksync,
            as_numpy=True,
        )
        self.metadata = StreamMetadata(info.name(), sample_rate, channel_count)
        return self.metadata

    def read_chunk(self) -> tuple[NDArray[np.float64], NDArray[np.float64]]:
        if self._inlet is None:
            raise EegSourceError("connect() must be called before read_chunk()")
        samples, timestamps = self._inlet.pull_chunk(
            timeout=0.1,
            max_samples=128,
            as_numpy=True,
        )
        if samples is None or len(samples) == 0:
            return np.empty((0, self.metadata.channel_count)), np.empty((0,))
        return np.asarray(samples, dtype=np.float64), np.asarray(timestamps, dtype=np.float64)

    def close(self) -> None:
        if self._inlet is not None:
            self._inlet.close_stream()
        self._inlet = None


class BrainFlowEegSource:
    """Read one configured BrainFlow EEG board without coupling it to the UI."""

    pace_replay = False

    def __init__(
        self,
        board_id: int,
        *,
        serial_port: str = "",
        poll_interval: float = 0.01,
    ) -> None:
        if isinstance(board_id, bool) or not isinstance(board_id, int):
            raise ValueError("board_id must be an integer")
        if not math.isfinite(poll_interval) or poll_interval < 0:
            raise ValueError("poll_interval must be a finite non-negative number")
        self.board_id = board_id
        self.serial_port = serial_port.strip()
        self.poll_interval = poll_interval
        self.metadata = StreamMetadata(f"BrainFlow board {board_id}", None, 0)
        self._board = None
        self._eeg_channels: tuple[int, ...] = ()
        self._timestamp_channel: int | None = None
        self._sample_rate = 0
        self._prepared = False
        self._streaming = False

    def connect(self) -> StreamMetadata:
        if self._board is not None:
            raise EegSourceError("BrainFlow source is already connected")
        try:
            from brainflow.board_shim import BoardShim, BrainFlowInputParams
        except ImportError as error:
            raise EegSourceError(
                "brainflow is missing; install the interface dependencies"
            ) from error

        try:
            sample_rate = int(BoardShim.get_sampling_rate(self.board_id))
            eeg_channels = tuple(
                int(channel) for channel in BoardShim.get_eeg_channels(self.board_id)
            )
            if sample_rate <= 0:
                raise EegSourceError("BrainFlow board reports an invalid sample rate")
            if (
                not eeg_channels
                or min(eeg_channels) < 0
                or len(set(eeg_channels)) != len(eeg_channels)
            ):
                raise EegSourceError("BrainFlow board reports invalid EEG channel indices")

            try:
                timestamp_channel = int(BoardShim.get_timestamp_channel(self.board_id))
            except Exception:
                timestamp_channel = -1

            params = BrainFlowInputParams()
            params.serial_port = self.serial_port
            board = BoardShim(self.board_id, params)
            self._board = board
            board.prepare_session()
            self._prepared = True
            board.start_stream(max(sample_rate * 10, 4096))
            self._streaming = True

            self._eeg_channels = eeg_channels
            self._timestamp_channel = timestamp_channel if timestamp_channel >= 0 else None
            self._sample_rate = sample_rate
            self.metadata = StreamMetadata(
                f"BrainFlow board {self.board_id}", sample_rate, len(eeg_channels)
            )
            return self.metadata
        except EegSourceError:
            self._close_after_connect_error()
            raise
        except Exception as error:
            self._close_after_connect_error()
            raise EegSourceError(
                f"Could not start BrainFlow board {self.board_id}: {error}"
            ) from error

    def _close_after_connect_error(self) -> None:
        try:
            self.close()
        except EegSourceError:
            pass

    def read_chunk(self) -> tuple[NDArray[np.float64], NDArray[np.float64]]:
        if self._board is None or not self._streaming:
            raise EegSourceError("connect() must be called before read_chunk()")

        empty = np.empty((0, self.metadata.channel_count), dtype=np.float64)
        try:
            if self._board.get_board_data_count() <= 0:
                if self.poll_interval:
                    time.sleep(self.poll_interval)
                return empty, np.empty((0,), dtype=np.float64)
            board_data = np.asarray(self._board.get_board_data(), dtype=np.float64)
            if board_data.ndim != 2:
                raise EegSourceError("BrainFlow returned data with an invalid shape")
            if board_data.shape[1] == 0:
                return empty, np.empty((0,), dtype=np.float64)
            if max(self._eeg_channels) >= board_data.shape[0]:
                raise EegSourceError("BrainFlow data is missing a configured EEG channel")

            samples = np.ascontiguousarray(board_data[list(self._eeg_channels), :].T)
            if (
                self._timestamp_channel is not None
                and self._timestamp_channel < board_data.shape[0]
            ):
                timestamps = board_data[self._timestamp_channel, :].copy()
            else:
                end = time.monotonic()
                timestamps = end - np.arange(samples.shape[0] - 1, -1, -1) / self._sample_rate
            return samples, np.asarray(timestamps, dtype=np.float64)
        except EegSourceError:
            raise
        except Exception as error:
            raise EegSourceError(f"Could not read BrainFlow board data: {error}") from error

    def close(self) -> None:
        board = self._board
        if board is None:
            return
        errors: list[str] = []
        if self._streaming:
            try:
                board.stop_stream()
            except Exception as error:
                errors.append(f"stop stream: {error}")
            self._streaming = False
        if self._prepared:
            try:
                board.release_session()
            except Exception as error:
                errors.append(f"release session: {error}")
            self._prepared = False
        self._board = None
        if errors:
            raise EegSourceError("Could not close BrainFlow board (" + "; ".join(errors) + ")")
