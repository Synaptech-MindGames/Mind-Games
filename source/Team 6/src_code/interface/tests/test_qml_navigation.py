from __future__ import annotations

import os
import time
from pathlib import Path

import pytest
from PySide6.QtCore import Property, QObject, QPointF, QUrl, Signal, Slot
from PySide6.QtGui import QCursor, QGuiApplication
from PySide6.QtQml import QQmlApplicationEngine
from PySide6.QtQuick import QQuickItem
from PySide6.QtTest import QTest

import mindgames_interface.app as interface_app
from mindgames_interface.game_launcher import GameLauncher
from mindgames_interface.games.registry import GameDefinition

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

    def __init__(self) -> None:
        super().__init__()
        self.launched: list[str] = []
        self._running = False
        self._available_games = [
            {"id": "demo", "name": "Demo game"},
            {"id": "second", "name": "Second game"},
        ]

    @Property(str, notify=statusChanged)
    def status(self) -> str:
        return "No game running"

    @Property(bool, notify=statusChanged)
    def running(self) -> bool:
        return self._running

    @Property("QVariantList", notify=statusChanged)
    def availableGames(self) -> list[dict[str, str]]:
        return self._available_games

    def update_games(self, games: list[dict[str, str]]) -> None:
        self._available_games = games
        self.statusChanged.emit()

    def set_running(self, running: bool) -> None:
        self._running = running
        self.statusChanged.emit()

    @Slot(str)
    def launchGame(self, game_id: str) -> None:
        self.launched.append(game_id)

    @Slot()
    def stop(self) -> None:
        pass


def _find_qml_item(root: QObject, object_name: str) -> QQuickItem | None:
    pending = [root.contentItem()]
    while pending:
        item = pending.pop()
        if item.objectName() == object_name:
            return item
        pending.extend(item.childItems())
    return None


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
    yield application, engine, root, games
    root.close()
    engine.deleteLater()
    application.processEvents()


def test_clicking_pico_park_banner_persists_launch_error(qml_window, tmp_path: Path) -> None:
    application, _engine, _root, _stub_games = qml_window
    engine = QQmlApplicationEngine()
    eeg = _EegStub()
    games = GameLauncher(
        engine,
        error_logger=interface_app._game_error_logger_for_path(
            tmp_path / "logs" / "dev-errors.log"
        ),
    )
    games._games = (
        GameDefinition(
            "pico-park",
            "Pico Park",
            str(tmp_path / "missing-pico-park.exe"),
            (),
        ),
    )
    engine.rootContext().setContextProperty("eeg", eeg)
    engine.rootContext().setContextProperty("games", games)
    qml_path = Path(__file__).parents[1] / "mindgames_interface" / "qml" / "Main.qml"
    engine.load(QUrl.fromLocalFile(str(qml_path)))
    assert engine.rootObjects(), "Main.qml did not load"
    root = engine.rootObjects()[0]
    try:
        application.processEvents()
        root.findChild(QObject, "playSectionButton").click()
        QTest.qWait(300)
        application.processEvents()
        banner = _find_qml_item(root, "gameBanner_pico-park")
        assert banner is not None
        banner.click()

        deadline = time.monotonic() + 5
        while not games.status.startswith("Game process error:") and time.monotonic() < deadline:
            application.processEvents()
            QTest.qWait(10)
        assert games.status.startswith("Game process error:")
    finally:
        games.stop()
        root.close()
        engine.deleteLater()
        application.processEvents()

    log = (tmp_path / "logs" / "dev-errors.log").read_text(encoding="utf-8")
    assert "Game Pico Park (pico-park): process error" in log
    assert "FailedToStart" in log
    assert "missing-pico-park.exe" in log


@pytest.mark.parametrize(
    ("button_name", "section", "required_controls"),
    [
        (
            "playSectionButton",
            "play",
            ("gameBannerRow",),
        ),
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
    application, _engine, root, _games = qml_window
    assert root.property("currentSection") == "home"
    assert root.findChild(QObject, button_name) is not None

    root.findChild(QObject, button_name).click()
    QTest.qWait(300)
    application.processEvents()

    assert root.property("currentSection") == section
    for control_name in required_controls:
        assert root.findChild(QObject, control_name) is not None
    if section == "play":
        for game_id in ("demo", "second"):
            assert _find_qml_item(root, f"gameBanner_{game_id}") is not None

    root.findChild(QObject, "homeButton").click()
    QTest.qWait(300)
    application.processEvents()
    assert root.property("currentSection") == "home"
    assert root.findChild(QObject, "playSectionButton") is not None


def test_home_section_options_are_stacked_vertically(qml_window) -> None:
    application, _engine, root, _games = qml_window
    QTest.qWait(50)
    application.processEvents()

    options = _find_qml_item(root, "homeSectionOptions")
    play = _find_qml_item(root, "playSectionButton")
    connect = _find_qml_item(root, "connectSectionButton")
    review = _find_qml_item(root, "reviewSectionButton")
    assert options is not None
    assert play is not None and connect is not None and review is not None
    assert play.y() + play.height() <= connect.y()
    assert connect.y() + connect.height() <= review.y()
    assert play.x() == pytest.approx(connect.x(), abs=1)
    assert play.width() == pytest.approx(connect.width(), abs=1)
    assert connect.width() == pytest.approx(review.width(), abs=1)


def test_game_banners_fill_row_and_launch_matching_game(qml_window) -> None:
    application, _engine, root, games = qml_window
    root.findChild(QObject, "playSectionButton").click()
    QTest.qWait(300)
    application.processEvents()

    row = _find_qml_item(root, "gameBannerRow")
    first = _find_qml_item(root, "gameBanner_demo")
    second = _find_qml_item(root, "gameBanner_second")
    assert row is not None and first is not None and second is not None
    assert first.width() == pytest.approx(second.width(), abs=1)
    assert first.width() + second.width() + 12 == pytest.approx(row.width(), abs=2)

    first.click()
    application.processEvents()
    assert games.launched == ["demo"]

    games.update_games(
        [
            *games.availableGames,
            {"id": "third", "name": "Third game"},
        ]
    )
    QTest.qWait(50)
    application.processEvents()
    banners = [
        _find_qml_item(root, f"gameBanner_{game_id}")
        for game_id in ("demo", "second", "third")
    ]
    assert all(banner is not None for banner in banners)
    assert sum(banner.width() for banner in banners if banner is not None) + 24 == pytest.approx(
        row.width(), abs=2
    )

    games.update_games([{"id": "single", "name": "One game"}])
    QTest.qWait(50)
    application.processEvents()
    single = _find_qml_item(root, "gameBanner_single")
    assert single is not None
    assert single.width() == pytest.approx(row.width(), abs=2)

    games.update_games(
        [
            {"id": "demo", "name": "Demo game"},
            {"id": "second", "name": "Second game"},
        ]
    )
    QTest.qWait(50)
    application.processEvents()

    root.findChild(QObject, "homeButton").click()
    QTest.qWait(300)
    application.processEvents()


def test_hovering_game_banner_reveals_launch_prompt(qml_window) -> None:
    application, _engine, root, _games = qml_window
    root.show()
    root.findChild(QObject, "playSectionButton").click()
    QTest.qWait(300)
    application.processEvents()
    banner = _find_qml_item(root, "gameBanner_demo")
    prompt = _find_qml_item(root, "launchPrompt_demo")
    assert banner is not None and prompt is not None
    assert banner.property("hoverEnabled") is True
    assert prompt.opacity() == 0
    if QGuiApplication.platformName() == "offscreen":
        root.findChild(QObject, "homeButton").click()
        QTest.qWait(300)
        pytest.skip("Offscreen Qt cannot deliver native pointer-hover events")

    root.requestActivate()
    QTest.qWait(300)
    center = banner.mapToScene(QPointF(banner.width() / 2, banner.height() / 2))
    QCursor.setPos(root.mapToGlobal(center.toPoint()))
    QTest.qWait(500)
    application.processEvents()

    assert prompt.opacity() == 1
    root.findChild(QObject, "homeButton").click()
    QTest.qWait(300)
    application.processEvents()


def test_empty_game_list_shows_empty_state_and_running_disables_banners(qml_window) -> None:
    application, _engine, root, games = qml_window
    root.findChild(QObject, "playSectionButton").click()
    QTest.qWait(300)
    application.processEvents()
    first = _find_qml_item(root, "gameBanner_demo")
    empty_state = _find_qml_item(root, "noGamesMessage")
    assert first is not None and empty_state is not None

    games.set_running(True)
    application.processEvents()
    assert first.property("enabled") is False

    games.update_games([])
    QTest.qWait(50)
    application.processEvents()
    assert empty_state.property("visible") is True

    games.update_games(
        [
            {"id": "demo", "name": "Demo game"},
            {"id": "second", "name": "Second game"},
        ]
    )
    games.set_running(False)
    root.findChild(QObject, "homeButton").click()
    QTest.qWait(300)
    application.processEvents()
