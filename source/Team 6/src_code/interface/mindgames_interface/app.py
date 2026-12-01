"""PySide6 application entry point."""

from __future__ import annotations

import sys
from pathlib import Path

from PySide6.QtCore import QUrl
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuickControls2 import QQuickStyle
from PySide6.QtWidgets import QApplication

from .acquisition import EegController
from .game_launcher import GameLauncher


def main() -> int:
    QQuickStyle.setStyle("Basic")
    application = QApplication(sys.argv)
    application.setApplicationName("Mind-Games Team 6 Interface")
    engine = QQmlApplicationEngine()
    eeg = EegController(engine)
    games = GameLauncher(engine)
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
