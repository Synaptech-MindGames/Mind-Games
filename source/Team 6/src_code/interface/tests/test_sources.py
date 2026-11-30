from __future__ import annotations

import csv
import sys
from types import ModuleType

import numpy as np
import pytest

from mindgames_interface.sources import CsvReplaySource, EegSourceError, LslEegSource


def _write_recording(path, rows) -> None:
    with path.open("w", newline="", encoding="utf-8") as output:
        writer = csv.writer(output)
        writer.writerow([""] + list(range(16)))
        writer.writerows(rows)


def test_csv_replay_reads_sample_index_and_sixteen_channels(tmp_path) -> None:
    path = tmp_path / "recording.csv"
    first = [float(index) for index in range(16)]
    second = [float(index + 10) for index in range(16)]
    _write_recording(path, [[0, *first], [1, *second]])
    source = CsvReplaySource(path, sample_rate=125, chunk_size=1)

    metadata = source.connect()
    samples, timestamps = source.read_chunk()
    next_samples, next_timestamps = source.read_chunk()
    empty_samples, _ = source.read_chunk()

    assert metadata.channel_count == 16
    assert samples.shape == (1, 16)
    assert samples[0].tolist() == first
    assert timestamps.tolist() == [0.0]
    assert next_samples[0].tolist() == second
    assert next_timestamps.tolist() == [1 / 125]
    assert empty_samples.shape == (0, 16)
    assert source.finished
    source.close()


def test_csv_replay_rejects_malformed_rows(tmp_path) -> None:
    path = tmp_path / "bad.csv"
    _write_recording(path, [[0, *([1.0] * 16)], [1, *(["bad"] * 16)]])
    source = CsvReplaySource(path, chunk_size=1)
    source.connect()
    source.read_chunk()

    with pytest.raises(EegSourceError, match="Invalid EEG row"):
        source.read_chunk()
    source.close()


def test_csv_replay_rejects_non_finite_sample_values(tmp_path) -> None:
    path = tmp_path / "non-finite.csv"
    _write_recording(path, [[0, *([float("nan")] * 16)]])
    source = CsvReplaySource(path)

    with pytest.raises(EegSourceError, match="no numeric EEG samples"):
        source.connect()


def test_csv_replay_accepts_channel_only_rows(tmp_path) -> None:
    path = tmp_path / "channels.csv"
    with path.open("w", newline="", encoding="utf-8") as output:
        writer = csv.writer(output)
        writer.writerow([float(index) for index in range(16)])
    source = CsvReplaySource(path)

    metadata = source.connect()
    samples, timestamps = source.read_chunk()

    assert metadata.channel_count == 16
    assert np.array_equal(samples[0], np.arange(16, dtype=float))
    assert timestamps.tolist() == [0.0]
    source.close()


def test_lsl_source_applies_clock_sync_and_reads_numpy_chunks(monkeypatch) -> None:
    class FakeInfo:
        def name(self):
            return "OpenBCI EEG"

        def channel_count(self):
            return 16

        def nominal_srate(self):
            return 125.0

    class FakeInlet:
        def __init__(self, info, **kwargs):
            assert info.name() == "OpenBCI EEG"
            assert kwargs["processing_flags"] == 1

        def pull_chunk(self, **kwargs):
            assert kwargs == {"timeout": 0.1, "max_samples": 128, "as_numpy": True}
            return np.ones((2, 16)), np.array([1.0, 1.008])

        def close_stream(self):
            pass

    pylsl = ModuleType("pylsl")
    pylsl.StreamInlet = FakeInlet
    pylsl.proc_clocksync = 1
    pylsl.resolve_byprop = lambda prop, value, timeout: [FakeInfo()]
    monkeypatch.setitem(sys.modules, "pylsl", pylsl)
    source = LslEegSource()

    metadata = source.connect()
    samples, timestamps = source.read_chunk()

    assert metadata.name == "OpenBCI EEG"
    assert metadata.sample_rate == 125
    assert metadata.channel_count == 16
    assert samples.shape == (2, 16)
    assert timestamps.tolist() == [1.0, 1.008]
    source.close()


def test_lsl_source_rejects_ambiguous_streams(monkeypatch) -> None:
    class FakeInfo:
        def __init__(self, name):
            self._name = name

        def name(self):
            return self._name

    pylsl = ModuleType("pylsl")
    pylsl.StreamInlet = lambda *_args, **_kwargs: None
    pylsl.proc_clocksync = 1
    pylsl.resolve_byprop = lambda *_args, **_kwargs: [FakeInfo("A"), FakeInfo("B")]
    monkeypatch.setitem(sys.modules, "pylsl", pylsl)

    with pytest.raises(EegSourceError, match="Multiple LSL EEG streams"):
        LslEegSource().connect()
