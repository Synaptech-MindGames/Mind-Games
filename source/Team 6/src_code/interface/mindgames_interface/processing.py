"""BrainFlow-backed signal processing without an unvalidated focus classifier."""

from __future__ import annotations

from collections import deque
from collections.abc import Callable

import numpy as np
from numpy.typing import NDArray

from .features import extract_time_domain_features
from .models import EegSnapshot

BANDS: tuple[tuple[str, float, float], ...] = (
    ("theta", 4.0, 8.0),
    ("alpha", 8.0, 13.0),
    ("beta", 13.0, 30.0),
)


def _brainflow_band_powers(
    window: NDArray[np.float64], sample_rate: int
) -> tuple[NDArray[np.float64], NDArray[np.float64]]:
    """Filter channel rows with BrainFlow, then calculate normalized band powers."""
    from brainflow.data_filter import DataFilter, FilterTypes

    filtered = np.ascontiguousarray(window.T, dtype=np.float64)
    high_cutoff = min(40.0, sample_rate / 2.0 - 1.0)
    if high_cutoff <= BANDS[-1][2]:
        raise ValueError("sample rate is too low for the configured beta band")
    for channel in filtered:
        DataFilter.perform_bandpass(
            channel,
            sample_rate,
            1.0,
            high_cutoff,
            4,
            FilterTypes.BUTTERWORTH_ZERO_PHASE.value,
            0.0,
        )
    band_edges = [(low, high) for _, low, high in BANDS]
    return DataFilter.get_custom_band_powers(
        filtered,
        band_edges,
        list(range(filtered.shape[0])),
        sample_rate,
        False,
    )


class EegProcessor:
    """Maintain a rolling window and expose inspectable signal features."""

    def __init__(
        self,
        source_name: str,
        sample_rate: int | None,
        channel_count: int,
        *,
        window_seconds: int = 4,
        bandpower_fn: Callable[
            [NDArray[np.float64], int], tuple[NDArray[np.float64], NDArray[np.float64]]
        ] = _brainflow_band_powers,
    ) -> None:
        if channel_count <= 0:
            raise ValueError("channel_count must be positive")
        if window_seconds <= 0:
            raise ValueError("window_seconds must be positive")
        self.source_name = source_name
        self.sample_rate = sample_rate
        self.channel_count = channel_count
        self.window_seconds = window_seconds
        self._bandpower_fn = bandpower_fn
        self._window_size = sample_rate * window_seconds if sample_rate else 0
        self._window: deque[NDArray[np.float64]] = deque(maxlen=self._window_size or 500)
        self._waveform: deque[float] = deque(maxlen=500)
        self._sample_count = 0
        self._latest_channels: tuple[float, ...] = ()
        self._band_powers: tuple[tuple[str, float], ...] = ()
        self._band_variation: tuple[tuple[str, float], ...] = ()
        self._task_feature_names: tuple[str, ...] = ()
        self._task_features: tuple[tuple[str, float], ...] = ()
        self._constant_channels: tuple[int, ...] = ()
        self._analysis_failure: str | None = None

    def set_task_feature_names(self, feature_names: tuple[str, ...]) -> None:
        """Select additional per-channel features for the next rolling window."""
        self._task_feature_names = tuple(feature_names)

    def consume(
        self,
        samples: NDArray[np.float64],
        timestamps: NDArray[np.float64],
    ) -> EegSnapshot | None:
        """Consume one ``(samples, channels)`` chunk and return its UI/game snapshot."""
        data = np.asarray(samples, dtype=np.float64)
        times = np.asarray(timestamps, dtype=np.float64).reshape(-1)
        if data.ndim != 2:
            raise ValueError("EEG samples must be a 2D samples-by-channels array")
        if data.shape[1] != self.channel_count:
            raise ValueError(
                f"expected {self.channel_count} channels, got {data.shape[1]}"
            )
        if len(times) != data.shape[0]:
            raise ValueError("each EEG sample must have a timestamp")
        if data.shape[0] == 0:
            return None

        self._sample_count += data.shape[0]
        self._task_features = ()
        self._constant_channels = ()
        timestamp = float(times[-1])
        if not np.isfinite(timestamp) or not np.isfinite(data).all():
            return self._snapshot(
                timestamp if np.isfinite(timestamp) else 0.0,
                "invalid_samples",
                "Non-finite samples detected; this chunk was not analyzed",
            )

        self._latest_channels = tuple(float(value) for value in data[-1])
        self._waveform.extend(float(value) for value in data[:, 0])
        self._window.extend(row.copy() for row in data)
        window = None
        if (
            self.sample_rate is not None
            and self.sample_rate > 0
            and self._window_size > 0
            and len(self._window) >= self._window_size
        ):
            window = np.ascontiguousarray(np.asarray(self._window), dtype=np.float64)
            if window.shape[0] >= 2:
                self._constant_channels = tuple(
                    int(index)
                    for index in np.flatnonzero(np.ptp(window, axis=0) == 0.0)
                )
            self._task_features = extract_time_domain_features(
                window,
                self._task_feature_names,
                self.sample_rate,
            )

        if self.sample_rate is None or self.sample_rate < 64:
            message = "Frequency features require a regular sample rate of at least 64 Hz"
        elif len(self._window) < self._window_size:
            remaining = self._window_size - len(self._window)
            message = f"Collecting {remaining} more samples for band powers"
        elif self._analysis_failure is not None:
            message = self._analysis_failure
        else:
            assert window is not None
            message = self._calculate_band_powers(window)

        return self._snapshot(timestamp, "finite_samples_only", message)

    def _calculate_band_powers(self, window: NDArray[np.float64]) -> str:
        assert self.sample_rate is not None
        try:
            powers, variation = self._bandpower_fn(window, self.sample_rate)
            if len(powers) != len(BANDS) or len(variation) != len(BANDS):
                raise ValueError("BrainFlow returned an unexpected number of bands")
            if not np.isfinite(powers).all() or not np.isfinite(variation).all():
                raise ValueError("BrainFlow returned non-finite band powers")
            self._band_powers = tuple(
                (band[0], float(value)) for band, value in zip(BANDS, powers, strict=True)
            )
            self._band_variation = tuple(
                (band[0], float(value)) for band, value in zip(BANDS, variation, strict=True)
            )
            return "Band powers are descriptive features, not a focus score"
        except Exception as error:  # Keep acquisition/UI alive if optional native DSP fails.
            self._analysis_failure = f"BrainFlow feature extraction unavailable: {error}"
            return self._analysis_failure

    def _snapshot(self, timestamp: float, quality: str, analysis_status: str) -> EegSnapshot:
        return EegSnapshot(
            source_name=self.source_name,
            timestamp=timestamp,
            sample_count=self._sample_count,
            sample_rate=self.sample_rate,
            channel_values=self._latest_channels,
            waveform=tuple(self._waveform),
            band_powers=self._band_powers,
            band_variation=self._band_variation,
            quality=quality,
            analysis_status=analysis_status,
            task_features=self._task_features,
            constant_channels=self._constant_channels,
        )
