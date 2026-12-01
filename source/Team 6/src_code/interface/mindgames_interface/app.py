"""PySide6 application entry point."""

from __future__ import annotations

import sys
from pathlib import Path

from PySide6.QtCore import QUrl
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuickControls2 import QQuickStyle
from PySide6.QtWidgets import QApplication

from .acquisition import EegController
from .cli import _append_dev_error, _dev_error_log_path, _is_source_root
from .game_launcher import GameErrorLogger, GameLauncher


def _runtime_dev_error_log_path(module_file: Path) -> Path | None:
    source_root = module_file.resolve().parents[1]
    if not _is_source_root(source_root):
        return None
    return _dev_error_log_path(source_root)


def _game_error_logger_for_path(error_log_path: Path | None) -> GameErrorLogger | None:
    if error_log_path is None:
        return None

    def log_game_error(
        command: list[str],
        working_directory: Path,
        detail: str,
        return_code: int | None,
        stdout: bytes,
        stderr: bytes,
    ) -> None:
        _append_dev_error(
            error_log_path,
            command=command,
            working_directory=working_directory,
            detail=detail,
            return_code=return_code,
            stdout=stdout,
            stderr=stderr,
        )

    return log_game_error


def main() -> int:
    QQuickStyle.setStyle("Basic")
    application = QApplication(sys.argv)
    application.setApplicationName("Mind-Games Team 6 Interface")
    engine = QQmlApplicationEngine()
    eeg = EegController(engine)
    error_log_path = _runtime_dev_error_log_path(Path(__file__))
    games = GameLauncher(
        engine,
        error_logger=_game_error_logger_for_path(error_log_path),
    )
    engine.rootContext().setContextProperty("eeg", eeg)
    engine.rootContext().setContextProperty("games", games)
    eeg.snapshotAvailable.connect(games.publish_eeg)
    eeg.actionAvailable.connect(games.publish_action)
    application.aboutToQuit.connect(eeg.shutdown)
    application.aboutToQuit.connect(games.stop)

    qml_path = Path(__file__).parent / "qml" / "Main.qml"
    engine.load(QUrl.fromLocalFile(str(qml_path)))
    if not engine.rootObjects():
        return 1
    return application.exec()
