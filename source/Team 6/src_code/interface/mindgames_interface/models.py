"""Small data contracts shared by acquisition, processing, and games."""

from __future__ import annotations

from dataclasses import dataclass
from typing import Any


@dataclass(frozen=True, slots=True)
class StreamMetadata:
    name: str
    sample_rate: int | None
    channel_count: int


@dataclass(frozen=True, slots=True)
class EegSnapshot:
    source_name: str
    timestamp: float
    sample_count: int
    sample_rate: int | None
    channel_values: tuple[float, ...]
    waveform: tuple[float, ...]
    band_powers: tuple[tuple[str, float], ...] = ()
    band_variation: tuple[tuple[str, float], ...] = ()
    quality: str = "ok"
    analysis_status: str = "Collecting EEG samples"
    task_features: tuple[tuple[str, float], ...] = ()
    constant_channels: tuple[int, ...] = ()

    def to_game_message(self) -> dict[str, Any]:
        """Return the versioned, serializable subset intended for game processes."""
        return {
            "version": 1,
            "type": "eeg_snapshot",
            "source": self.source_name,
            "timestamp": self.timestamp,
            "sample_count": self.sample_count,
            "sample_rate": self.sample_rate,
            "channels": list(self.channel_values),
            "band_powers": dict(self.band_powers),
            "quality": self.quality,
        }
