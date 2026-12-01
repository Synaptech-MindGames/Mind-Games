"""Explicit-consent raw EEG CSV recording for one acquisition session."""

from __future__ import annotations

import csv
import math
import os
from pathlib import Path
from typing import TextIO

import numpy as np
from numpy.typing import ArrayLike


def _open_exclusive_csv(path: Path) -> TextIO:
    descriptor = os.open(path, os.O_CREAT | os.O_EXCL | os.O_WRONLY, 0o600)
    try:
        return os.fdopen(descriptor, "w", encoding="utf-8", newline="")
    except Exception:
        os.close(descriptor)
        raise


class RawRecordingWriter:
    """Append raw samples to a new user-selected file only after explicit consent."""

    def __init__(
        self,
        path: str | Path,
        channel_count: int,
        *,
        consent_confirmed: bool,
    ) -> None:
        if consent_confirmed is not True:
            raise PermissionError("explicit participant consent is required for raw recording")
        if (
            isinstance(channel_count, bool)
            or not isinstance(channel_count, int)
            or channel_count <= 0
        ):
            raise ValueError("channel_count must be a positive integer")
        self.path = Path(path).expanduser()
        if self.path.suffix.casefold() != ".csv":
            raise ValueError("raw EEG recordings must use a .csv destination")
        self.channel_count = channel_count
        self._file: TextIO = _open_exclusive_csv(self.path)
        self._writer = csv.writer(self._file, lineterminator="\n")
        self._closed = False
        try:
            self._writer.writerow(("timestamp", *(f"ch{index}" for index in range(channel_count))))
            self._file.flush()
        except Exception:
            self._file.close()
            self._closed = True
            raise

    def write_chunk(self, samples: ArrayLike, timestamps: ArrayLike) -> None:
        """Write source values in order, before filtering or feature extraction."""
        if self._closed:
            raise ValueError("raw recording is already closed")
        data = np.asarray(samples, dtype=np.float64)
        times = np.asarray(timestamps, dtype=np.float64)
        if data.ndim != 2:
            raise ValueError("raw EEG samples must be a 2D samples-by-channels array")
        if data.shape[1] != self.channel_count:
            raise ValueError(f"expected {self.channel_count} channels, got {data.shape[1]}")
        if times.ndim != 1:
            raise ValueError("raw EEG timestamps must be a 1D array")
        if data.shape[0] != len(times):
            raise ValueError("each raw EEG sample must have a timestamp")
        for timestamp, row in zip(times, data, strict=True):
            self._writer.writerow((float(timestamp), *(float(value) for value in row)))
        self._file.flush()

    def close(self) -> None:
        """Flush and close the session file; safe to call more than once."""
        if self._closed:
            return
        try:
            self._file.flush()
        finally:
            self._file.close()
            self._closed = True


class EventMarkerWriter:
    """Write consented operator annotations to a separate exclusive CSV sidecar."""

    def __init__(self, path: str | Path, *, consent_confirmed: bool) -> None:
        if consent_confirmed is not True:
            raise PermissionError("explicit participant consent is required for event markers")
        self.path = Path(path).expanduser()
        if self.path.suffix.casefold() != ".csv":
            raise ValueError("event marker sidecars must use a .csv destination")
        self._file = _open_exclusive_csv(self.path)
        self._writer = csv.writer(self._file, lineterminator="\n")
        self._closed = False
        try:
            self._writer.writerow(("timestamp", "label"))
            self._file.flush()
        except Exception:
            self._file.close()
            self._closed = True
            raise

    def write_marker(self, timestamp: float, label: str) -> None:
        if self._closed:
            raise ValueError("event marker sidecar is already closed")
        if isinstance(timestamp, bool):
            raise ValueError("event marker timestamp must be finite")
        try:
            numeric_timestamp = float(timestamp)
        except (TypeError, ValueError, OverflowError) as error:
            raise ValueError("event marker timestamp must be finite") from error
        normalized_label = " ".join(label.split()) if isinstance(label, str) else ""
        if not math.isfinite(numeric_timestamp):
            raise ValueError("event marker timestamp must be finite")
        if (
            not normalized_label
            or len(normalized_label) > 120
            or "\x00" in normalized_label
        ):
            raise ValueError("event marker label must contain 1 to 120 non-NUL characters")
        self._writer.writerow((numeric_timestamp, normalized_label))
        self._file.flush()

    def close(self) -> None:
        if self._closed:
            return
        try:
            self._file.flush()
        finally:
            self._file.close()
            self._closed = True
