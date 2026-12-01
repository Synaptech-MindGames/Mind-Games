"""Task-selected time-domain EEG features for the rolling processing window."""

from __future__ import annotations

import math
import re
from collections import defaultdict

import numpy as np
from numpy.typing import NDArray

_CHANNEL_FEATURE = re.compile(
    r"ch(0|[1-9][0-9]*)\."
    r"(demeaned_rms|peak_to_peak|waveform_length|hjorth_activity|hjorth_mobility|hjorth_complexity)"
)


def extract_time_domain_features(
    window: NDArray[np.float64],
    feature_names: tuple[str, ...],
    sample_rate: int,
) -> tuple[tuple[str, float], ...]:
    """Compute only requested channel features; channel indices are zero-based.

    Features use the raw rolling window (no artifact correction). Unknown names, invalid
    windows, and out-of-range channel indices are omitted so downstream action gates abstain.
    """
    if not feature_names or sample_rate <= 0:
        return ()
    data = np.asarray(window, dtype=np.float64)
    if data.ndim != 2 or data.shape[0] < 2 or not np.isfinite(data).all():
        return ()

    requested: dict[int, set[str]] = defaultdict(set)
    for name in feature_names:
        match = _CHANNEL_FEATURE.fullmatch(name)
        if match is not None:
            requested[int(match.group(1))].add(match.group(2))

    extracted: dict[str, float] = {}
    for channel_index, names in requested.items():
        if channel_index >= data.shape[1]:
            continue
        values = data[:, channel_index]
        needs_activity = bool(
            names & {"demeaned_rms", "hjorth_activity", "hjorth_mobility", "hjorth_complexity"}
        )
        centered = values - np.mean(values) if needs_activity else None
        activity = float(np.var(centered)) if centered is not None else 0.0

        needs_difference = bool(
            names & {"waveform_length", "hjorth_mobility", "hjorth_complexity"}
        )
        difference = np.diff(values) if needs_difference else None
        derivative = difference * sample_rate if difference is not None else None
        derivative_activity = float(np.var(derivative)) if derivative is not None else 0.0

        if "demeaned_rms" in names and centered is not None:
            extracted[f"ch{channel_index}.demeaned_rms"] = float(
                np.sqrt(np.mean(np.square(centered)))
            )
        if "peak_to_peak" in names:
            extracted[f"ch{channel_index}.peak_to_peak"] = float(np.ptp(values))
        if "waveform_length" in names and difference is not None:
            extracted[f"ch{channel_index}.waveform_length"] = float(
                np.sum(np.abs(difference))
            )
        if "hjorth_activity" in names:
            extracted[f"ch{channel_index}.hjorth_activity"] = activity
        if "hjorth_mobility" in names:
            mobility = math.sqrt(derivative_activity / activity) if activity > 0 else 0.0
            extracted[f"ch{channel_index}.hjorth_mobility"] = mobility
        if "hjorth_complexity" in names:
            if derivative is None or derivative.size < 2:
                complexity = 0.0
            else:
                second_derivative = np.diff(derivative) * sample_rate
                second_activity = float(np.var(second_derivative))
                if activity > 0 and derivative_activity > 0:
                    mobility = math.sqrt(derivative_activity / activity)
                    derivative_mobility = math.sqrt(second_activity / derivative_activity)
                    complexity = derivative_mobility / mobility if mobility > 0 else 0.0
                else:
                    complexity = 0.0
            extracted[f"ch{channel_index}.hjorth_complexity"] = complexity

    return tuple(
        (name, extracted[name])
        for name in feature_names
        if name in extracted and math.isfinite(extracted[name])
    )
