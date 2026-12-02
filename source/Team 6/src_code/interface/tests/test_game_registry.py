from __future__ import annotations

import json
from pathlib import Path

import pytest

from mindgames_interface.games.registry import load_game_registry


def test_bundled_manifest_registers_only_pico_park_without_launch_arguments() -> None:
    manifest = Path(__file__).resolve().parents[1] / "mindgames_interface" / "games.json"

    games = load_game_registry(manifest)

    assert [game.id for game in games] == ["pico-park"]
    pico_park = games[0]
    assert pico_park.name == "Pico Park"
    assert pico_park.program == "mindgames-pico-park"
    assert pico_park.args == ()
    assert pico_park.working_directory == ""


def test_registry_rejects_duplicate_normalized_ids(tmp_path) -> None:
    path = tmp_path / "games.json"
    path.write_text(
        json.dumps(
            [
                {"id": "demo", "name": "First", "program": "python", "args": []},
                {"id": " demo ", "name": "Second", "program": "python", "args": []},
            ]
        ),
        encoding="utf-8",
    )

    with pytest.raises(ValueError, match="duplicate game id"):
        load_game_registry(path)


def test_registry_requires_arguments_as_an_array_of_strings(tmp_path) -> None:
    path = tmp_path / "games.json"
    path.write_text(
        json.dumps([{"id": "demo", "name": "Demo", "program": "python", "args": "-m demo"}]),
        encoding="utf-8",
    )

    with pytest.raises(ValueError, match="args must be an array"):
        load_game_registry(path)
