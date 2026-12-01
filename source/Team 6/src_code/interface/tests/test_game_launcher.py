from __future__ import annotations

import os
import sys
import time
from pathlib import Path

import pytest

os.environ.setdefault("QT_QPA_PLATFORM", "offscreen")
os.environ.setdefault("QT_QUICK_BACKEND", "software")

from PySide6.QtGui import QGuiApplication
from PySide6.QtTest import QTest

import mindgames_interface.app as interface_app
from mindgames_interface.game_launcher import GameLauncher
from mindgames_interface.games.registry import GameDefinition


@pytest.fixture(scope="module")
def qt_application():
    application = QGuiApplication.instance() or QGuiApplication([])
    yield application


def _wait_for_status(application: QGuiApplication, launcher: GameLauncher, expected: str) -> None:
    deadline = time.monotonic() + 5
    while launcher.status != expected and time.monotonic() < deadline:
        application.processEvents()
        QTest.qWait(10)
    assert launcher.status == expected


def _make_launcher(
    tmp_path: Path,
    qt_application: QGuiApplication,
    game: GameDefinition,
) -> tuple[GameLauncher, Path]:
    log_path = tmp_path / "logs" / "dev-errors.log"
    launcher = GameLauncher(
        error_logger=interface_app._game_error_logger_for_path(log_path),
    )
    launcher._games = (game,)
    return launcher, log_path


def test_runtime_error_log_is_enabled_only_for_a_source_checkout(tmp_path: Path) -> None:
    module_path = Path(interface_app.__file__)
    source_root = module_path.resolve().parents[1]
    assert interface_app._runtime_dev_error_log_path(module_path) == (
        source_root / "logs" / "dev-errors.log"
    )

    installed_module = tmp_path / "site-packages" / "mindgames_interface" / "app.py"
    assert interface_app._runtime_dev_error_log_path(installed_module) is None
    assert interface_app._game_error_logger_for_path(None) is None


def test_nonzero_game_exit_is_durably_logged_with_process_output(
    tmp_path: Path,
    qt_application: QGuiApplication,
) -> None:
    game = GameDefinition(
        "pico-park",
        "Pico Park",
        sys.executable,
        (
            "-c",
            "import sys; print('pico park stdout diagnostic'); "
            "print('pico park stderr diagnostic', file=sys.stderr); sys.exit(23)",
        ),
    )
    launcher, log_path = _make_launcher(tmp_path, qt_application, game)
    try:
        launcher.launchGame(game.id)
        _wait_for_status(qt_application, launcher, "Pico Park exited with code 23")
    finally:
        launcher.stop()

    log = log_path.read_text(encoding="utf-8")
    assert "Game Pico Park (pico-park): process exited with code 23" in log
    assert "Exit code: 23" in log
    assert "pico park stdout diagnostic" in log
    assert "pico park stderr diagnostic" in log


def test_failed_game_process_start_is_durably_logged(
    tmp_path: Path,
    qt_application: QGuiApplication,
) -> None:
    game = GameDefinition(
        "pico-park",
        "Pico Park",
        str(tmp_path / "missing-pico-park.exe"),
        (),
    )
    launcher, log_path = _make_launcher(tmp_path, qt_application, game)
    try:
        launcher.launchGame(game.id)
        deadline = time.monotonic() + 5
        while not launcher.status.startswith("Game process error:") and time.monotonic() < deadline:
            qt_application.processEvents()
            QTest.qWait(10)
        assert launcher.status.startswith("Game process error:")
    finally:
        launcher.stop()

    log = log_path.read_text(encoding="utf-8")
    assert "Game Pico Park (pico-park): process error" in log
    assert "FailedToStart" in log
    assert "missing-pico-park.exe" in log
