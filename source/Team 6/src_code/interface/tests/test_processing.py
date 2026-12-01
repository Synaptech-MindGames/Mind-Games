from __future__ import annotations

import numpy as np
import pytest

from mindgames_interface.acquisition import EegController
from mindgames_interface.processing import EegProcessor


def test_processor_emits_descriptive_band_features_after_window() -> None:
    calls = []

    def fake_bandpower(window, sample_rate):
        calls.append((window.copy(), sample_rate))
        return np.array([0.2, 0.5, 0.3]), np.array([0.1, 0.2, 0.3])

    processor = EegProcessor(
        "replay",
        64,
        2,
        window_seconds=1,
        bandpower_fn=fake_bandpower,
    )
    samples = np.arange(128, dtype=float).reshape(64, 2)
    timestamps = np.arange(64, dtype=float) / 64

    snapshot = processor.consume(samples, timestamps)

    assert snapshot is not None
    assert snapshot.sample_count == 64
    assert snapshot.channel_values == (126.0, 127.0)
    assert dict(snapshot.band_powers) == {"theta": 0.2, "alpha": 0.5, "beta": 0.3}
    assert snapshot.analysis_status.endswith("not a focus score")
    assert calls[0][0].shape == (64, 2)
    assert calls[0][1] == 64


def test_processor_waits_for_window_and_discards_non_finite_chunks() -> None:
    processor = EegProcessor("replay", 64, 2, window_seconds=1, bandpower_fn=lambda *_: None)
    samples = np.ones((8, 2), dtype=float)
    snapshot = processor.consume(samples, np.arange(8, dtype=float))

    assert snapshot is not None
    assert snapshot.band_powers == ()
    assert "more samples" in snapshot.analysis_status

    invalid = samples.copy()
    invalid[0, 0] = np.nan
    invalid_snapshot = processor.consume(invalid, np.arange(8, 16, dtype=float))
    assert invalid_snapshot is not None
    assert invalid_snapshot.quality == "invalid_samples"
    assert invalid_snapshot.sample_count == 16
    assert invalid_snapshot.channel_values == (1.0, 1.0)


def test_processor_flags_exact_constant_channel_as_unverified_ui_warning() -> None:
    processor = EegProcessor("replay", 4, 2, window_seconds=1)
    first = processor.consume(
        np.array([[0.0, 1.0], [1.0, 1.0]]),
        np.array([0.0, 0.25]),
    )
    assert first is not None
    assert first.constant_channels == ()

    snapshot = processor.consume(
        np.array([[2.0, 1.0], [3.0, 1.0]]),
        np.array([0.5, 0.75]),
    )

    assert snapshot is not None
    assert snapshot.constant_channels == (1,)
    assert snapshot.quality == "finite_samples_only"
    assert "constant_channels" not in snapshot.to_game_message()
    status = EegController._format_quality_status(snapshot)
    assert "possible flatline on ch1" in status
    assert "electrode quality not assessed" in status


def test_constant_channel_warning_clears_when_rolling_window_varies() -> None:
    processor = EegProcessor("replay", 4, 2, window_seconds=1)
    first = processor.consume(np.ones((4, 2)), np.arange(4, dtype=float) / 4)
    assert first is not None
    assert first.constant_channels == (0, 1)

    next_samples = np.column_stack((np.arange(4, 8), [0.0, 1.0, 0.0, 1.0]))
    second = processor.consume(next_samples, np.arange(4, 8, dtype=float) / 4)

    assert second is not None
    assert second.constant_channels == ()
    assert second.quality == "finite_samples_only"


def test_processor_rejects_shape_and_timestamp_mismatch() -> None:
    processor = EegProcessor("replay", 125, 2)
    with pytest.raises(ValueError, match="expected 2 channels"):
        processor.consume(np.ones((2, 3)), np.array([0.0, 1.0]))
    with pytest.raises(ValueError, match="each EEG sample"):
        processor.consume(np.ones((2, 2)), np.array([0.0]))
