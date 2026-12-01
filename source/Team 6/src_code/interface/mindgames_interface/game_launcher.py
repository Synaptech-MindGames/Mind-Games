"""Qt process adapter for registry-defined Python/Rust mini-games."""

from __future__ import annotations

import sys
from pathlib import Path
from typing import Any

from PySide6.QtCore import Property, QObject, QProcess, QProcessEnvironment, QTimer, Signal, Slot

from .actions import ActionDecision
from .game_host import GameHost
from .games.registry import GameDefinition, load_game_registry
from .models import EegSnapshot


class GameLauncher(QObject):
    statusChanged = Signal()

    def __init__(self, parent: QObject | None = None) -> None:
        super().__init__(parent)
        self._manifest_path = Path(__file__).with_name("games.json")
        self._status = "No game running"
        self._process: QProcess | None = None
        self._current_game: GameDefinition | None = None
        self._host = GameHost(self._on_game_message)
        try:
            self._games = load_game_registry(self._manifest_path)
        except ValueError as error:
            self._games = ()
            self._status = f"Game registry error: {error}"

    @Property(str, notify=statusChanged)
    def status(self) -> str:
        return self._status

    @Property(bool, notify=statusChanged)
    def running(self) -> bool:
        return (
            self._process is not None
            and self._process.state() != QProcess.ProcessState.NotRunning
        )

    @Property("QVariantList", notify=statusChanged)
    def availableGames(self) -> list[dict[str, str]]:
        return [game.to_qml() for game in self._games]

    def _set_status(self, value: str) -> None:
        self._status = value
        self.statusChanged.emit()

    def _resolve_program(self, game: GameDefinition) -> str:
        if game.program == "{python}":
            return sys.executable
        path = Path(game.program).expanduser()
        if path.is_absolute():
            return str(path)
        if "/" in game.program or "\\" in game.program:
            resolved = (self._manifest_path.parent / path).resolve()
            if not resolved.is_file():
                raise ValueError(f"game executable does not exist: {resolved}")
            return str(resolved)
        # Bare command names are resolved by QProcess through the inherited PATH.
        return game.program

    def _resolve_working_directory(self, game: GameDefinition) -> str | None:
        if not game.working_directory:
            return None
        path = Path(game.working_directory).expanduser()
        if not path.is_absolute():
            path = self._manifest_path.parent / path
        path = path.resolve()
        if not path.is_dir():
            raise ValueError(f"game working directory does not exist: {path}")
        return str(path)

    @Slot(str)
    def launchGame(self, game_id: str) -> None:
        if self.running:
            self._set_status("A game is already running")
            return
        game = next((candidate for candidate in self._games if candidate.id == game_id), None)
        if game is None:
            self._set_status(f"Game is not registered: {game_id}")
            return
        try:
            program = self._resolve_program(game)
            working_directory = self._resolve_working_directory(game)
            port, token = self._host.start()
        except (OSError, RuntimeError, ValueError) as error:
            self._host.stop()
            self._set_status(f"Could not prepare game: {error}")
            return

        process = QProcess(self)
        environment = QProcessEnvironment.systemEnvironment()
        environment.insert("MINDGAMES_HOST", "127.0.0.1")
        environment.insert("MINDGAMES_PORT", str(port))
        environment.insert("MINDGAMES_TOKEN", token)
        environment.insert("MINDGAMES_GAME_ID", game.id)
        process.setProcessEnvironment(environment)
        if working_directory is not None:
            process.setWorkingDirectory(working_directory)
        process.finished.connect(self._on_process_finished)
        process.errorOccurred.connect(self._on_process_error)
        self._process = process
        self._current_game = game
        self._set_status(f"Starting {game.name}…")
        process.start(program, list(game.args))

    @Slot(object)
    def publish_eeg(self, snapshot: EegSnapshot) -> None:
        if snapshot.quality == "invalid_samples":
            return
        if self.running:
            self._host.send_message(snapshot.to_game_message())

    @Slot(object)
    def publish_action(self, decision: ActionDecision) -> None:
        if self.running:
            self._host.send_message(decision.to_game_message())

    @Slot()
    def stop(self) -> None:
        process = self._process
        if process is None or process.state() == QProcess.ProcessState.NotRunning:
            self._host.stop()
            self._process = None
            self._current_game = None
            self._set_status("No game running")
            return
        process.terminate()

        def kill_if_running() -> None:
            if process.state() != QProcess.ProcessState.NotRunning:
                process.kill()

        QTimer.singleShot(1500, kill_if_running)
        self._host.stop()
        self._set_status("Stopping game…")

    def _on_game_message(self, message: dict[str, Any]) -> None:
        if message.get("type") == "connected":
            name = self._current_game.name if self._current_game else "Game"
            self._set_status(f"{name} connected · waiting for EEG")
        elif message.get("type") == "status":
            text = message.get("message", "Game status received")
            if isinstance(text, str):
                self._set_status(text[:200])

    def _on_process_error(self, _error: QProcess.ProcessError) -> None:
        process = self._process
        detail = process.errorString() if process is not None else "unknown process error"
        self._host.stop()
        if process is None or process.state() == QProcess.ProcessState.NotRunning:
            self._process = None
        self._set_status(f"Game process error: {detail}")

    def _on_process_finished(self, exit_code: int, _exit_status: QProcess.ExitStatus) -> None:
        self._host.stop()
        game = self._current_game
        self._process = None
        self._current_game = None
        name = game.name if game else "Game"
        status = f"{name} finished" if exit_code == 0 else f"{name} exited with code {exit_code}"
        self._set_status(status)
