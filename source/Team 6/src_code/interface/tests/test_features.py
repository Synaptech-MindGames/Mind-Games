from __future__ import annotations

import numpy as np

from mindgames_interface.features import extract_time_domain_features
from mindgames_interface.processing import EegProcessor


def test_time_domain_features_match_known_signal_values() -> None:
    signal = np.array([[0.0], [1.0], [0.0], [-1.0]])
    requested = (
        "ch0.demeaned_rms",
        "ch0.peak_to_peak",
        "ch0.waveform_length",
        "ch0.hjorth_activity",
        "ch0.hjorth_mobility",
    )

    features = dict(extract_time_domain_features(signal, requested, sample_rate=2))

    assert set(features) == set(requested)
    assert np.isclose(features["ch0.demeaned_rms"], np.sqrt(0.5))
    assert features["ch0.peak_to_peak"] == 2.0
    assert features["ch0.waveform_length"] == 3.0
    assert features["ch0.hjorth_activity"] == 0.5
    assert np.isclose(features["ch0.hjorth_mobility"], 8.0 / 3.0)


def test_short_window_returns_finite_hjorth_complexity() -> None:
    features = extract_time_domain_features(
        np.array([[0.0], [1.0]]),
        ("ch0.hjorth_complexity",),
        sample_rate=2,
    )

    assert features == (("ch0.hjorth_complexity", 0.0),)


def test_extractor_omits_unrequested_unsupported_and_out_of_range_features() -> None:
    signal = np.column_stack((np.array([0.0, 1.0, 0.0, -1.0]), np.ones(4)))
    features = extract_time_domain_features(
        signal,
        ("ch1.peak_to_peak", "ch0.hjorth_complexity", "ch3.demeaned_rms", "ch0.gamma"),
        sample_rate=2,
    )

    assert features[0] == ("ch1.peak_to_peak", 0.0)
    assert len(features) == 2
    assert features[1][0] == "ch0.hjorth_complexity"
    assert np.isfinite(features[1][1])


def test_processor_computes_only_selected_features_and_keeps_them_internal() -> None:
    processor = EegProcessor("replay", 4, 2, window_seconds=1)
    processor.set_task_feature_names(
        ("ch0.demeaned_rms", "ch1.peak_to_peak", "ch0.unsupported")
    )
    samples = np.column_stack((np.array([0.0, 1.0, 0.0, -1.0]), np.ones(4)))
    snapshot = processor.consume(samples, np.arange(4, dtype=float) / 4)

    assert snapshot is not None
    assert snapshot.quality == "finite_samples_only"
    assert dict(snapshot.task_features) == {
        "ch0.demeaned_rms": float(np.sqrt(0.5)),
        "ch1.peak_to_peak": 0.0,
    }
    assert "task_features" not in snapshot.to_game_message()
