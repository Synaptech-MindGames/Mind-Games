from __future__ import annotations

import os
from pathlib import Path

import pytest
from PySide6.QtCore import Property, QObject, QUrl, Signal, Slot
from PySide6.QtGui import QGuiApplication
from PySide6.QtQml import QQmlApplicationEngine

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
os.environ.setdefault("QT_QUICK_BACKEND", "software")


class _EegStub(QObject):
    statusChanged = Signal()
    snapshotChanged = Signal()

    @Property(str, notify=statusChanged)
    def status(self) -> str:
        return "No EEG source connected"

    @Property(str, notify=snapshotChanged)
    def rawRecordingPathText(self) -> str:
        return "No destination selected"

    @Property(bool, notify=snapshotChanged)
    def rawRecordingConsent(self) -> bool:
        return False

    @Property(bool, notify=snapshotChanged)
    def acquisitionRunning(self) -> bool:
        return False

    @Property(bool, notify=snapshotChanged)
    def canMarkEvent(self) -> bool:
        return False

    @Property(str, notify=snapshotChanged)
    def sourceName(self) -> str:
        return "No source"

    @Property(str, notify=snapshotChanged)
    def sampleRateText(self) -> str:
        return "Irregular / unknown"

    @Property(str, notify=snapshotChanged)
    def channelCountText(self) -> str:
        return "—"

    @Property(str, notify=snapshotChanged)
    def sampleCountText(self) -> str:
        return "0"

    @Property("QVariantList", notify=snapshotChanged)
    def waveform(self) -> list[float]:
        return []

    @Property(str, notify=snapshotChanged)
    def analysisStatus(self) -> str:
        return "Waiting for samples"

    @Property(str, notify=snapshotChanged)
    def qualityStatus(self) -> str:
        return "No signal data"

    @Property(str, notify=snapshotChanged)
    def thetaText(self) -> str:
        return "—"

    @Property(str, notify=snapshotChanged)
    def alphaText(self) -> str:
        return "—"

    @Property(str, notify=snapshotChanged)
    def betaText(self) -> str:
        return "—"

    @Slot(str)
    def connectLsl(self, _name: str) -> None:
        pass

    @Slot(str, str)
    def connectBrainFlow(self, _board_id: str, _serial_port: str) -> None:
        pass

    @Slot()
    def openReplay(self) -> None:
        pass

    @Slot()
    def chooseRawRecordingPath(self) -> None:
        pass

    @Slot(bool)
    def setRawRecordingConsent(self, _confirmed: bool) -> None:
        pass

    @Slot(str)
    def markEvent(self, _label: str) -> None:
        pass

    @Slot()
    def stop(self) -> None:
        pass


class _GamesStub(QObject):
    statusChanged = Signal()

    @Property(str, notify=statusChanged)
    def status(self) -> str:
        return "No game running"

    @Property(bool, notify=statusChanged)
    def running(self) -> bool:
        return False

    @Property("QVariantList", notify=statusChanged)
    def availableGames(self) -> list[dict[str, str]]:
        return [{"id": "demo", "name": "Demo game"}]

    @Slot(str)
    def launchGame(self, _game_id: str) -> None:
        pass

    @Slot()
    def stop(self) -> None:
        pass


@pytest.fixture(scope="module")
def qml_window():
    os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
    os.environ.setdefault("QT_QUICK_BACKEND", "software")
    application = QGuiApplication.instance() or QGuiApplication([])
    engine = QQmlApplicationEngine()
    eeg = _EegStub()
    games = _GamesStub()
    engine.rootContext().setContextProperty("eeg", eeg)
    engine.rootContext().setContextProperty("games", games)
    qml_path = Path(__file__).parents[1] / "mindgames_interface" / "qml" / "Main.qml"
    engine.load(QUrl.fromLocalFile(str(qml_path)))
    assert engine.rootObjects(), "Main.qml did not load"
    root = engine.rootObjects()[0]
    application.processEvents()
    yield application, engine, root
    root.close()
    engine.deleteLater()
    application.processEvents()


@pytest.mark.parametrize(
    ("button_name", "section", "required_controls"),
    [
        ("playSectionButton", "play", ("gamePicker", "launchGameButton", "stopGameButton")),
        (
            "connectSectionButton",
            "connect",
            (
                "replayButton",
                "connectLslButton",
                "connectBrainFlowButton",
                "rawRecordingConsent",
                "markEventButton",
                "stopEegButton",
            ),
        ),
        ("reviewSectionButton", "review", ("waveform",)),
    ],
)
def test_home_cards_open_their_sections_and_home_returns(
    qml_window,
    button_name: str,
    section: str,
    required_controls: tuple[str, ...],
) -> None:
    application, _engine, root = qml_window
    assert root.property("currentSection") == "home"
    assert root.findChild(QObject, button_name) is not None

    root.findChild(QObject, button_name).click()
    application.processEvents()

    assert root.property("currentSection") == section
    for control_name in required_controls:
        assert root.findChild(QObject, control_name) is not None

    root.findChild(QObject, "homeButton").click()
    application.processEvents()
    assert root.property("currentSection") == "home"
    assert root.findChild(QObject, "playSectionButton") is not None
