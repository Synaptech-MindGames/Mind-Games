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
        '[project]\nname = "mindgames-team6-interface"\n'
        "[project.optional-dependencies]\n"
        'dev = ["ruff>=0.9,<1"]\n',
        encoding="utf-8",
    )
    return path


def test_pyproject_registers_mindgames_and_preserves_existing_command() -> None:
    project_file = Path(__file__).parents[1] / "pyproject.toml"
    with project_file.open("rb") as source:
        scripts = tomllib.load(source)["project"]["scripts"]

    assert scripts["mindgames"] == "mindgames_interface.cli:app"
    assert scripts["mindgames-interface"] == "mindgames_interface.cli:app"


def test_pico_park_declares_fast_debug_and_optimized_release_profiles() -> None:
    manifest = Path(__file__).parents[2] / "pico_park" / "Cargo.toml"
    with manifest.open("rb") as source:
        profiles = tomllib.load(source)["profile"]

    assert profiles["dev"] == {"opt-level": 0, "debug": True, "incremental": True}
    assert profiles["release"] == {"opt-level": 3, "debug": False, "incremental": False}


def test_color_output_respects_no_color_and_force_color(monkeypatch: pytest.MonkeyPatch) -> None:
    for name in ("NO_COLOR", "FORCE_COLOR", "CLICOLOR", "CLICOLOR_FORCE"):
        monkeypatch.delenv(name, raising=False)
    monkeypatch.setenv("TERM", "dumb")

    assert not cli._color_output_enabled()

    monkeypatch.setenv("FORCE_COLOR", "1")
    assert cli._color_output_enabled()

    monkeypatch.setenv("NO_COLOR", "1")
    assert not cli._color_output_enabled()


def test_colorized_build_tools_follow_terminal_color_setting(
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    commands = [
        ["C:\\toolchain\\cargo.exe", "build"],
        [sys.executable, "-m", "pip", "install", "package"],
        [sys.executable, "-m", "ruff", "check", "."],
    ]
    monkeypatch.setattr(cli, "_color_output_enabled", lambda: True)

    assert [cli._colorize_command(command) for command in commands] == [
        ["C:\\toolchain\\cargo.exe", "--color", "always", "build"],
        commands[1],
        [sys.executable, "-m", "ruff", "--color", "always", "check", "."],
    ]

    monkeypatch.setattr(cli, "_color_output_enabled", lambda: False)
    assert [cli._colorize_command(command) for command in commands] == commands


def test_dev_error_logs_strip_terminal_color_sequences(tmp_path: Path) -> None:
    log_path = tmp_path / "logs" / "dev-errors.log"
    cli._append_dev_error(
        log_path,
        command=None,
        working_directory=tmp_path,
        stdout="\x1b[31mcompiler failed\x1b[0m\n",
    )

    log_contents = log_path.read_text(encoding="utf-8")
    assert "compiler failed" in log_contents
    assert "\x1b[" not in log_contents


def test_build_mode_builds_release_wheel_without_running_application(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(root))
    commands = []
    steps = []
    monkeypatch.setattr(cli, "_ensure_pip", lambda _root: None)
    monkeypatch.setattr(cli, "_run_safe_lint_fixer", lambda path: steps.append(("lint", path)))
    monkeypatch.setattr(
        cli,
        "_build_rust_games",
        lambda path, *, release: steps.append(("rust", path, release)),
    )
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    result = runner.invoke(cli.app, ["--build"])

    assert result.exit_code == 0, result.output
    assert steps == [("lint", root), ("rust", root, True)]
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
    steps = []
    monkeypatch.setattr(cli, "_run_safe_lint_fixer", lambda path: steps.append(("lint", path)))
    monkeypatch.setattr(
        cli,
        "_build_rust_games",
        lambda path, *, release: steps.append(("rust", path, release)),
    )
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    result = runner.invoke(cli.app, ["--build"])

    assert result.exit_code == 0, result.output
    assert steps == [("lint", root), ("rust", root, True)]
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


@pytest.mark.parametrize("mode", ("--dev", "--build"))
def test_build_workflows_colorize_progress_when_enabled(
    mode: str,
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(root))
    monkeypatch.setattr(cli, "_color_output_enabled", lambda: True)
    monkeypatch.setattr(cli, "_ensure_pip", lambda _root: None)
    monkeypatch.setattr(cli, "_run_safe_lint_fixer", lambda _root: None)
    monkeypatch.setattr(cli, "_build_rust_games", lambda _root, *, release: None)
    monkeypatch.setattr(cli, "_run_command", lambda _args, _cwd: None)

    result = runner.invoke(cli.app, [mode], color=True)

    assert result.exit_code == 0, result.output
    assert "\x1b[" in result.output


def test_dev_mode_installs_editable_checkout_with_developer_tools(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(root))
    commands = []
    steps = []
    monkeypatch.setattr(cli, "_ensure_pip", lambda _root: None)
    monkeypatch.setattr(cli, "_run_safe_lint_fixer", lambda path: steps.append(("lint", path)))
    monkeypatch.setattr(
        cli,
        "_build_rust_games",
        lambda path, *, release: steps.append(("rust", path, release)),
    )
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    result = runner.invoke(cli.app, ["--dev"])

    assert result.exit_code == 0, result.output
    assert commands == [([sys.executable, "-m", "pip", "install", "--editable", ".[dev]"], root)]
    assert steps == [("lint", root), ("rust", root, False)]
    assert "mindgames run" in result.output


def test_dev_mode_persists_failed_command_output_across_runs_and_build_clears_it(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setenv("MINDGAMES_SOURCE_ROOT", str(root))
    monkeypatch.setattr(cli, "_ensure_pip", lambda _root: None)
    run_command = cli._run_command

    def fail_logged_step(path: Path) -> None:
        run_command(
            [
                sys.executable,
                "-c",
                "import sys; print('simulated stdout context'); "
                "print('simulated compiler failure', file=sys.stderr); sys.exit(17)",
            ],
            path,
        )

    monkeypatch.setattr(cli, "_run_safe_lint_fixer", fail_logged_step)

    def route_dev_command(arguments: list[str], path: Path) -> None:
        if "pip" not in arguments or "install" not in arguments:
            fail_logged_step(path)

    monkeypatch.setattr(cli, "_run_command", route_dev_command)

    first = runner.invoke(cli.app, ["--dev"])
    assert first.exit_code == 17
    log_path = root / "logs" / "dev-errors.log"
    first_log = log_path.read_text(encoding="utf-8")
    assert "Exit code: 17" in first_log
    assert "stdout:\nsimulated stdout context\n" in first_log
    assert "stderr:\nsimulated compiler failure\n" in first_log
    assert "simulated stdout context" in first.output
    assert "simulated compiler failure" in first.output

    second = runner.invoke(cli.app, ["--dev"])
    assert second.exit_code == 17
    repeated_log = log_path.read_text(encoding="utf-8")
    assert repeated_log.count("Development error") == 2
    assert repeated_log.count("stderr:\nsimulated compiler failure\n") == 2

    def fail_release(_path: Path) -> None:
        raise RuntimeError("release failure")

    monkeypatch.setattr(cli, "_run_safe_lint_fixer", fail_release)
    build = runner.invoke(cli.app, ["--build"])
    assert build.exit_code != 0
    assert log_path.read_text(encoding="utf-8") == ""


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


def test_safe_lint_fixer_uses_ruff_without_unsafe_fixes(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    commands = []
    monkeypatch.setattr(cli, "_ensure_ruff", lambda _root: None)
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    cli._run_safe_lint_fixer(root)

    assert commands == [
        (
            [
                sys.executable,
                "-m",
                "ruff",
                "check",
                "--fix",
                "--config",
                "unsafe-fixes=false",
                ".",
            ],
            root,
        )
    ]
    assert "--unsafe-fixes" not in commands[0][0]


def test_missing_ruff_is_installed_only_inside_a_virtual_environment(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    availability = iter((False, True))
    commands = []
    monkeypatch.setattr(cli, "_ruff_is_available", lambda _root: next(availability))
    monkeypatch.setattr(cli, "_is_virtual_environment", lambda: True)
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    cli._ensure_ruff(root)

    assert commands == [([sys.executable, "-m", "pip", "install", "ruff>=0.9,<1"], root)]


def test_missing_ruff_does_not_modify_system_python(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "checkout")
    monkeypatch.setattr(cli, "_ruff_is_available", lambda _root: False)
    monkeypatch.setattr(cli, "_is_virtual_environment", lambda: False)
    monkeypatch.setattr(
        cli,
        "_run_command",
        lambda *_args, **_kwargs: pytest.fail("must not install Ruff into system Python"),
    )

    with pytest.raises(cli.typer.Exit):
        cli._ensure_ruff(root)


def test_finds_all_rust_manifests_but_skips_build_and_reference_directories(
    tmp_path: Path,
) -> None:
    root = _source_root(tmp_path / "source" / "Team 6" / "src_code" / "interface")
    manifests = [
        root.parent / "pico_park" / "Cargo.toml",
        root.parent / "another_game" / "Cargo.toml",
    ]
    for manifest in manifests:
        manifest.parent.mkdir(parents=True)
        manifest.write_text('[package]\nname = "test-game"\n', encoding="utf-8")
    for ignored in (
        root.parent / ".Inspirations" / "reference" / "Cargo.toml",
        root.parent / "pico_park" / "target" / "nested" / "Cargo.toml",
    ):
        ignored.parent.mkdir(parents=True, exist_ok=True)
        ignored.write_text('[package]\nname = "ignored"\n', encoding="utf-8")

    assert cli._find_rust_manifests(root) == sorted(manifests)


def test_builds_every_rust_manifest_and_installs_pico_park_by_profile(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "source" / "Team 6" / "src_code" / "interface")
    manifests = [
        root.parent / "game_a" / "Cargo.toml",
        root.parent / "pico_park" / "Cargo.toml",
    ]
    for manifest in manifests:
        manifest.parent.mkdir(parents=True)
        package_name = (
            cli.PICO_PARK_PACKAGE_NAME
            if manifest.parent.name == "pico_park"
            else "another-mini-game"
        )
        manifest.write_text(f'[package]\nname = "{package_name}"\n', encoding="utf-8")
    pico_park_manifest = manifests[1]
    commands = []
    monkeypatch.setattr(
        cli.shutil,
        "which",
        lambda name: "/toolchain/cargo" if name == "cargo" else None,
    )
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    cli._build_rust_games(root, release=False)
    cli._build_rust_games(root, release=True)

    expected_debug = [
        (
            [
                "/toolchain/cargo",
                "build",
                "--all-targets",
                "--manifest-path",
                str(manifest),
                "--profile",
                "dev",
                "--verbose",
            ],
            manifest.parent,
        )
        for manifest in manifests
    ]
    expected_release = [
        (
            [
                "/toolchain/cargo",
                "build",
                "--all-targets",
                "--manifest-path",
                str(manifest),
                "--release",
            ],
            manifest.parent,
        )
        for manifest in manifests
    ]
    expected_install = [
        (
            [
                "/toolchain/cargo",
                "install",
                "--path",
                str(pico_park_manifest.parent),
                "--locked",
                "--force",
                "--profile",
                profile,
                "--bin",
                cli.PICO_PARK_PACKAGE_NAME,
            ],
            pico_park_manifest.parent,
        )
        for profile in ("dev", "release")
    ]
    expected_commands = (
        expected_debug + [expected_install[0]] + expected_release + [expected_install[1]]
    )
    assert commands == expected_commands


def test_rust_workflow_fails_if_pico_park_manifest_is_missing(
    tmp_path: Path,
    monkeypatch: pytest.MonkeyPatch,
) -> None:
    root = _source_root(tmp_path / "source" / "Team 6" / "src_code" / "interface")
    other_manifest = root.parent / "another_game" / "Cargo.toml"
    other_manifest.parent.mkdir(parents=True)
    other_manifest.write_text('[package]\nname = "another-mini-game"\n', encoding="utf-8")
    commands = []
    monkeypatch.setattr(
        cli.shutil,
        "which",
        lambda name: "/toolchain/cargo" if name == "cargo" else None,
    )
    monkeypatch.setattr(cli, "_run_command", lambda args, cwd: commands.append((args, cwd)))

    with pytest.raises(cli.typer.Exit) as error:
        cli._build_rust_games(root, release=False)

    assert error.value.exit_code == 1
    assert commands == []


def test_help_lists_build_modes_and_regular_commands() -> None:
    result = runner.invoke(cli.app, ["--help"])

    assert result.exit_code == 0
    assert "--build" in result.output
    assert "--dev" in result.output
    assert "run" in result.output
    assert "doctor" in result.output
