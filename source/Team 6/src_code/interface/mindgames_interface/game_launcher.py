"""Qt process adapter for registry-defined Python/Rust mini-games."""

from __future__ import annotations

import sys
from collections.abc import Callable
from pathlib import Path
from typing import Any

from PySide6.QtCore import Property, QObject, QProcess, QProcessEnvironment, QTimer, Signal, Slot

from .actions import ActionDecision
from .game_host import GameHost
from .games.registry import GameDefinition, load_game_registry
from .models import EegSnapshot

GameErrorLogger = Callable[[list[str], Path, str, int | None, bytes, bytes], None]
MAX_LOGGED_PROCESS_OUTPUT_BYTES = 64 * 1024


class GameLauncher(QObject):
    statusChanged = Signal()

    def __init__(
        self,
        parent: QObject | None = None,
        *,
        error_logger: GameErrorLogger | None = None,
    ) -> None:
        super().__init__(parent)
        self._manifest_path = Path(__file__).with_name("games.json")
        self._status = "No game running"
        self._process: QProcess | None = None
        self._current_game: GameDefinition | None = None
        self._current_command: list[str] = []
        self._current_working_directory = Path.cwd()
        self._process_stdout = bytearray()
        self._process_stderr = bytearray()
        self._process_failure_logged = False
        self._stop_requested = False
        self._error_logger = error_logger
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
        command = [game.program, *game.args]
        process_working_directory = Path.cwd()
        try:
            program = self._resolve_program(game)
            command = [program, *game.args]
            working_directory = self._resolve_working_directory(game)
            if working_directory is not None:
                process_working_directory = Path(working_directory)
            port, token = self._host.start()
        except (OSError, RuntimeError, ValueError) as error:
            self._host.stop()
            self._record_game_error(
                game,
                command,
                process_working_directory,
                f"could not prepare game process: {error}",
                return_code=1,
            )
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
        if self._error_logger is not None:
            process.readyReadStandardOutput.connect(self._capture_process_output)
            process.readyReadStandardError.connect(self._capture_process_output)
        self._process = process
        self._current_game = game
        self._current_command = command
        self._current_working_directory = process_working_directory
        self._process_stdout.clear()
        self._process_stderr.clear()
        self._process_failure_logged = False
        self._stop_requested = False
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
            self._current_command = []
            self._stop_requested = False
            self._set_status("No game running")
            return
        self._stop_requested = True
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

    def _capture_process_output(self) -> None:
        process = self._process
        if process is None or self._error_logger is None:
            return
        self._append_recent_output(
            self._process_stdout,
            bytes(process.readAllStandardOutput()),
        )
        self._append_recent_output(
            self._process_stderr,
            bytes(process.readAllStandardError()),
        )

    @staticmethod
    def _append_recent_output(buffer: bytearray, output: bytes) -> None:
        buffer.extend(output)
        overflow = len(buffer) - MAX_LOGGED_PROCESS_OUTPUT_BYTES
        if overflow > 0:
            del buffer[:overflow]

    def _record_game_error(
        self,
        game: GameDefinition,
        command: list[str],
        working_directory: Path,
        detail: str,
        *,
        return_code: int | None = None,
        stdout: bytes = b"",
        stderr: bytes = b"",
    ) -> None:
        if self._error_logger is None:
            return
        self._error_logger(
            command,
            working_directory,
            f"Game {game.name} ({game.id}): {detail}",
            return_code,
            stdout,
            stderr,
        )

    def _on_process_error(self, error: QProcess.ProcessError) -> None:
        process = self._process
        detail = process.errorString() if process is not None else "unknown process error"
        self._capture_process_output()
        game = self._current_game
        if game is not None and not self._stop_requested and not self._process_failure_logged:
            error_name = getattr(error, "name", str(error))
            self._record_game_error(
                game,
                self._current_command,
                self._current_working_directory,
                f"process error {error_name}: {detail}",
                stdout=bytes(self._process_stdout),
                stderr=bytes(self._process_stderr),
            )
            self._process_failure_logged = True
        self._host.stop()
        if process is None or process.state() == QProcess.ProcessState.NotRunning:
            self._process = None
        self._set_status(f"Game process error: {detail}")

    def _on_process_finished(self, exit_code: int, _exit_status: QProcess.ExitStatus) -> None:
        self._capture_process_output()
        self._host.stop()
        game = self._current_game
        if (
            game is not None
            and exit_code != 0
            and not self._stop_requested
            and not self._process_failure_logged
        ):
            self._record_game_error(
                game,
                self._current_command,
                self._current_working_directory,
                f"process exited with code {exit_code}",
                return_code=exit_code,
                stdout=bytes(self._process_stdout),
                stderr=bytes(self._process_stderr),
            )
        self._process = None
        self._current_game = None
        self._current_command = []
        self._stop_requested = False
        name = game.name if game else "Game"
        status = f"{name} finished" if exit_code == 0 else f"{name} exited with code {exit_code}"
        self._set_status(status)
