from __future__ import annotations

import csv
import sys
from types import ModuleType

import numpy as np
import pytest

from mindgames_interface.sources import (
    BrainFlowEegSource,
    CsvReplaySource,
    EegSourceError,
    LslEegSource,
)


def _write_recording(path, rows) -> None:
    with path.open("w", newline="", encoding="utf-8") as output:
        writer = csv.writer(output)
        writer.writerow([""] + list(range(16)))
        writer.writerows(rows)


def _install_fake_brainflow(monkeypatch, board_data):
    state = {"data": np.asarray(board_data, dtype=float)}

    class FakeInputParams:
        serial_port = ""

    class FakeBoardShim:
        def __init__(self, board_id, params):
            state["board_id"] = board_id
            state["serial_port"] = params.serial_port

        @staticmethod
        def get_sampling_rate(_board_id):
            return 250

        @staticmethod
        def get_eeg_channels(_board_id):
            return [1, 2]

        @staticmethod
        def get_timestamp_channel(_board_id):
            return 3

        def prepare_session(self):
            state["prepared"] = True

        def start_stream(self, buffer_samples):
            state["buffer_samples"] = buffer_samples
            state["streaming"] = True

        def get_board_data_count(self):
            return state["data"].shape[1]

        def get_board_data(self):
            return state["data"].copy()

        def stop_stream(self):
            state["streaming"] = False
            state["stopped"] = True

        def release_session(self):
            state["prepared"] = False
            state["released"] = True

    package = ModuleType("brainflow")
    package.__path__ = []
    shim = ModuleType("brainflow.board_shim")
    shim.BrainFlowInputParams = FakeInputParams
    shim.BoardShim = FakeBoardShim
    monkeypatch.setitem(sys.modules, "brainflow", package)
    monkeypatch.setitem(sys.modules, "brainflow.board_shim", shim)
    return state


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


def test_brainflow_source_maps_eeg_rows_and_releases_board(monkeypatch) -> None:
    board_data = np.array(
        [
            [10.0, 11.0],
            [1.1, 1.2],
            [2.1, 2.2],
            [50.0, 50.004],
        ]
    )
    state = _install_fake_brainflow(monkeypatch, board_data)
    source = BrainFlowEegSource(42, serial_port=" COM3 ")

    metadata = source.connect()
    samples, timestamps = source.read_chunk()
    source.close()

    assert metadata.name == "BrainFlow board 42"
    assert metadata.sample_rate == 250
    assert metadata.channel_count == 2
    assert samples.tolist() == [[1.1, 2.1], [1.2, 2.2]]
    assert timestamps.tolist() == [50.0, 50.004]
    assert state["serial_port"] == "COM3"
    assert state["buffer_samples"] == 4096
    assert state["stopped"] is True
    assert state["released"] is True


def test_brainflow_source_returns_empty_chunk_when_board_has_no_data(monkeypatch) -> None:
    _install_fake_brainflow(monkeypatch, np.empty((4, 0)))
    source = BrainFlowEegSource(42, poll_interval=0)
    source.connect()

    samples, timestamps = source.read_chunk()
    source.close()

    assert samples.shape == (0, 2)
    assert timestamps.shape == (0,)
