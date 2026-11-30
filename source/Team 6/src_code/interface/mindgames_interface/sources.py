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
