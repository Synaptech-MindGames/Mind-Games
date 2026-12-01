from __future__ import annotations

import sys
import tomllib
from pathlib import Path

import pytest
from typer.testing import CliRunner

from mindgames_interface import cli

runner = CliRunner()


def _source_root(path: Path) -> Path:
    path.mkdir(parents=True, exist_ok=True)
    (path / "mindgames_interface").mkdir()
    (path / "pyproject.toml").write_text(
        '[project]\nname = "mindgames-team6-interface"\n',
        encoding="utf-8",
    )
    return path


def test_pyproject_registers_mindgames_and_preserves_existing_command() -> None:
    project_file = Path(__file__).parents[1] / "pyproject.toml"
    with project_file.open("rb") as source:
        scripts = tomllib.load(source)["project"]["scripts"]

    assert scripts["mindgames"] == "mindgames_interface.cli:app"
    assert scripts["mindgames-interface"] == "mindgames_interface.cli:app"


def test_build_mode_builds_release_wheel_without_running_application(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(root))
    commands = []
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    result = runner.invoke(cli.app, ["--build"])

    assert result.exit_code == 0, result.output
    assert commands == [
        (
            [
                sys.executable,
                "-m",
                "pip",
                "wheel",
                "--no-deps",
                "--wheel-dir",
                str(root / "dist"),
                ".",
            ],
            root,
        )
    ]
    assert (root / "dist").is_dir()
    assert "Release wheel written" in result.output


def test_build_mode_restores_missing_pip_inside_virtual_environment(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(root))
    monkeypatch.setattr(cli, "_is_virtual_environment", lambda: True)
    pip_checks = iter((False, True))
    monkeypatch.setattr(cli, "_pip_is_available", lambda _cwd: next(pip_checks))
    commands = []
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    result = runner.invoke(cli.app, ["--build"])

    assert result.exit_code == 0, result.output
    assert commands == [
        ([sys.executable, "-m", "ensurepip", "--upgrade"], root),
        (
            [
                sys.executable,
                "-m",
                "pip",
                "wheel",
                "--no-deps",
                "--wheel-dir",
                str(root / "dist"),
                ".",
            ],
            root,
        ),
    ]
    assert "restoring it with ensurepip" in result.output


def test_build_mode_does_not_bootstrap_pip_outside_virtual_environment(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(root))
    monkeypatch.setattr(cli, "_pip_is_available", lambda _cwd: False)
    monkeypatch.setattr(cli, "_is_virtual_environment", lambda: False)
    monkeypatch.setattr(
        cli,
        "_run_command",
        lambda *_args, **_kwargs: pytest.fail("must not bootstrap pip outside a venv"),
    )

    result = runner.invoke(cli.app, ["--build"])

    assert result.exit_code == 1
    assert "not an isolated virtual environment" in result.output


def test_dev_mode_installs_editable_checkout_with_developer_tools(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(root))
    commands = []
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    result = runner.invoke(cli.app, ["--dev"])

    assert result.exit_code == 0, result.output
    assert commands == [
        ([sys.executable, "-m", "pip", "install", "--editable", ".[dev]"], root)
    ]
    assert "mindgames run" in result.output


def test_build_and_dev_modes_are_mutually_exclusive() -> None:
    result = runner.invoke(cli.app, ["--build", "--dev"])

    assert result.exit_code == 2
    assert "mutually exclusive" in result.output


def test_build_mode_cannot_be_combined_with_another_command() -> None:
    result = runner.invoke(cli.app, ["--build", "doctor"])

    assert result.exit_code == 2
    assert "cannot be combined with a command" in result.output


def test_editable_install_finds_its_source_checkout(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    monkeypatch.delenv("MINDGAMES_SOURCE_ROOT", raising=False)

    assert cli._find_source_root() == Path(__file__).parents[1].resolve()


def test_source_root_override_must_point_to_this_project(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    invalid_root = tmp_path / "not-mindgames"
    invalid_root.mkdir()
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(invalid_root))

    with pytest.raises(RuntimeError, match="not a Mind-Games interface checkout"):
        cli._find_source_root()


def test_help_lists_build_modes_and_regular_commands() -> None:
    result = runner.invoke(cli.app, ["--help"])

    assert result.exit_code == 0
    assert "--build" in result.output
    assert "--dev" in result.output
    assert "run" in result.output
    assert "doctor" in result.output
