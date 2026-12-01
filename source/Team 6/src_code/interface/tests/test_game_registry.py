from __future__ import annotations

import json
from pathlib import Path

import pytest

from mindgames_interface.games.registry import load_game_registry


def test_bundled_manifest_registers_pico_park_and_preserves_protocol_demo() -> None:
    manifest = Path(__file__).resolve().parents[1] / "mindgames_interface" / "games.json"

    games = load_game_registry(manifest)

    assert [game.id for game in games] == ["pico-park", "protocol-demo"]
    pico_park = games[0]
    assert pico_park.name == "Pico Park (BCI mode)"
    assert pico_park.program == "mindgames-pico-park"
    assert pico_park.args == ("--mode", "bci")
    assert pico_park.working_directory == ""

    protocol_demo = games[1]
    assert protocol_demo.program == "{python}"
    assert protocol_demo.args == ("-m", "mindgames_interface.games.protocol_demo")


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
