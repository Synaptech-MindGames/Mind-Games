"""Explicit-consent raw EEG CSV recording for one acquisition session."""

from __future__ import annotations

import csv
import os
from pathlib import Path
from typing import TextIO

import numpy as np
from numpy.typing import ArrayLike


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
        descriptor = os.open(
            self.path,
            os.O_CREAT | os.O_EXCL | os.O_WRONLY,
            0o600,
        )
        try:
            self._file: TextIO = os.fdopen(
                descriptor,
                "w",
                encoding="utf-8",
                newline="",
            )
        except Exception:
            os.close(descriptor)
            raise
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
