"""Validated JSON registry for independently launched mini-games."""

from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path
from typing import Any


@dataclass(frozen=True, slots=True)
class GameDefinition:
    id: str
    name: str
    program: str
    args: tuple[str, ...]
    working_directory: str = ""

    def to_qml(self) -> dict[str, str]:
        return {"id": self.id, "name": self.name}


def load_game_registry(path: str | Path) -> tuple[GameDefinition, ...]:
    registry_path = Path(path)
    try:
        document: Any = json.loads(registry_path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as error:
        raise ValueError(f"could not read game registry {registry_path}: {error}") from error
    if not isinstance(document, list):
        raise ValueError("game registry must be a JSON array")

    games: list[GameDefinition] = []
    seen_ids: set[str] = set()
    for index, item in enumerate(document):
        if not isinstance(item, dict):
            raise ValueError(f"game entry {index} must be an object")
        game_id = item.get("id")
        name = item.get("name")
        program = item.get("program")
        args = item.get("args", [])
        working_directory = item.get("working_directory", "")
        if not isinstance(game_id, str) or not game_id.strip():
            raise ValueError(f"game entry {index} needs a non-empty id")
        normalized_id = game_id.strip()
        if normalized_id in seen_ids:
            raise ValueError(f"duplicate game id: {normalized_id}")
        if not isinstance(name, str) or not name.strip():
            raise ValueError(f"game {game_id} needs a non-empty name")
        if not isinstance(program, str) or not program.strip():
            raise ValueError(f"game {game_id} needs a program")
        if not isinstance(args, list) or not all(isinstance(arg, str) for arg in args):
            raise ValueError(f"game {game_id} args must be an array of strings")
        if not isinstance(working_directory, str):
            raise ValueError(f"game {game_id} working_directory must be a string")
        games.append(
            GameDefinition(
                normalized_id,
                name.strip(),
                program.strip(),
                tuple(args),
                working_directory.strip(),
            )
        )
        seen_ids.add(normalized_id)
    return tuple(games)
