"""Typer commands for launching and diagnosing the interface."""

from __future__ import annotations

import importlib.metadata
import os
import platform
import re
import shlex
import shutil
import subprocess
import sys
import tempfile
import threading
import tomllib
from contextvars import ContextVar
from datetime import UTC, datetime
from pathlib import Path

import typer

app = typer.Typer(help="Team 6's modular EEG interface")
DEV_ERROR_LOG_NAME = "dev-errors.log"
PICO_PARK_PACKAGE_NAME = "mindgames-pico-park"
_ANSI_ESCAPE = re.compile(r"\x1b\[[0-?]*[ -/]*[@-~]")
_ACTIVE_DEV_ERROR_LOG: ContextVar[Path | None] = ContextVar("mindgames_dev_error_log", default=None)
_DEV_FAILURE_RECORDED: ContextVar[bool] = ContextVar(
    "mindgames_dev_failure_recorded",
    default=False,
)


def _color_output_enabled() -> bool:
    if os.environ.get("NO_COLOR"):
        return False
    if os.environ.get("FORCE_COLOR") == "0" or os.environ.get("CLICOLOR") == "0":
        return False
    if os.environ.get("FORCE_COLOR") or os.environ.get("CLICOLOR_FORCE") not in (
        None,
        "",
        "0",
    ):
        return True
    if os.environ.get("TERM", "").lower() == "dumb":
        return False
    return bool(getattr(sys.stdout, "isatty", lambda: False)())


def _colorize_command(arguments: list[str]) -> list[str]:
    if not arguments or not _color_output_enabled():
        return arguments

    executable = arguments[0].replace("\\", "/").rsplit("/", 1)[-1].casefold()
    if executable.endswith(".exe"):
        executable = executable[:-4]
    if executable == "cargo":
        return [arguments[0], "--color", "always", *arguments[1:]]
    if arguments[1:3] == ["-m", "ruff"]:
        return [*arguments[:3], "--color", "always", *arguments[3:]]
    return arguments


def _echo_status(message: str, *, color: str = "cyan") -> None:
    typer.secho(message, fg=color, bold=True, color=_color_output_enabled())


def _echo_error(message: str) -> None:
    typer.secho(message, fg="red", bold=True, err=True, color=_color_output_enabled())


@app.command()
def run() -> None:
    """Start the PySide6 interface."""
    from .app import main

    raise typer.Exit(main())


@app.command()
def doctor() -> None:
    """Check core dependencies and report visible LSL EEG streams."""
    typer.echo(f"Python: {platform.python_version()} ({sys.executable})")
    for package in ("PySide6", "brainflow", "numpy", "pylsl", "msgpack", "typer"):
        try:
            version = importlib.metadata.version(package)
        except importlib.metadata.PackageNotFoundError:
            typer.echo(f"{package}: MISSING")
        else:
            typer.echo(f"{package}: {version}")

    try:
        from pylsl import resolve_byprop

        streams = resolve_byprop("type", "EEG", timeout=1.0)
    except Exception as error:
        typer.echo(f"LSL discovery: unavailable ({error})")
    else:
        if not streams:
            typer.echo("LSL discovery: no EEG streams found")
        else:
            typer.echo("LSL EEG streams:")
            for stream in streams:
                typer.echo(
                    f"  {stream.name()} · {stream.channel_count()} channels · "
                    f"{stream.nominal_srate()} Hz"
                )


def _is_source_root(candidate: Path) -> bool:
    project_file = candidate / "pyproject.toml"
    package_dir = candidate / "mindgames_interface"
    if not project_file.is_file() or not package_dir.is_dir():
        return False
    try:
        with project_file.open("rb") as stream:
            project = tomllib.load(stream).get("project")
    except (OSError, tomllib.TOMLDecodeError):
        return False
    return isinstance(project, dict) and project.get("name") == "mindgames-team6-interface"


def _find_source_root() -> Path:
    configured_root = os.environ.get("MINDGAMES_SOURCE_ROOT")
    if configured_root:
        root = Path(configured_root).expanduser().resolve()
        if _is_source_root(root):
            return root
        raise RuntimeError(
            f"MINDGAMES_SOURCE_ROOT is not a Mind-Games interface checkout: {root}"
        )

    module_root = Path(__file__).resolve().parents[1]
    working_directory = Path.cwd().resolve()
    candidates = (module_root, working_directory, *working_directory.parents)
    seen: set[Path] = set()
    for candidate in candidates:
        resolved = candidate.resolve()
        if resolved not in seen and _is_source_root(resolved):
            return resolved
        seen.add(resolved)
    raise RuntimeError(
        "Source checkout not found. Run this mode from the interface checkout or set "
        "MINDGAMES_SOURCE_ROOT."
    )


def _dev_error_log_path(source_root: Path) -> Path:
    return source_root / "logs" / DEV_ERROR_LOG_NAME


def _clear_dev_error_log(source_root: Path) -> None:
    path = _dev_error_log_path(source_root)
    path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    with path.open("w", encoding="utf-8") as log:
        log.flush()
        os.fsync(log.fileno())


def _append_dev_error(
    path: Path,
    *,
    command: list[str] | None,
    working_directory: Path,
    detail: str | None = None,
    return_code: int | None = None,
    stdout: bytes | str = b"",
    stderr: bytes | str = b"",
) -> None:
    try:
        path.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
        descriptor = os.open(path, os.O_WRONLY | os.O_CREAT | os.O_APPEND, 0o600)
        with os.fdopen(descriptor, "a", encoding="utf-8") as log:
            log.write(f"\n[{datetime.now(UTC).isoformat()}] Development error\n")
            if command:
                log.write(f"Command: {shlex.join(command)}\n")
            log.write(f"Working directory: {working_directory}\n")
            if return_code is not None:
                log.write(f"Exit code: {return_code}\n")
            if detail:
                log.write(f"Error: {detail.rstrip()}\n")
            for stream_name, stream_output in (("stdout", stdout), ("stderr", stderr)):
                output_text = (
                    stream_output.decode("utf-8", errors="replace")
                    if isinstance(stream_output, bytes)
                    else stream_output
                )
                output_text = _ANSI_ESCAPE.sub("", output_text)
                if output_text:
                    log.write(f"{stream_name}:\n")
                    log.write(output_text)
                    if not output_text.endswith("\n"):
                        log.write("\n")
            if not stdout and not stderr and not detail:
                log.write("No process output captured.\n")
            log.flush()
            os.fsync(log.fileno())
    except OSError as error:
        _echo_error(f"Could not persist development error log at {path}: {error}")


def _echo_dev_error(message: str, working_directory: Path | None = None) -> None:
    _echo_error(message)
    error_log_path = _ACTIVE_DEV_ERROR_LOG.get()
    if error_log_path is None or _DEV_FAILURE_RECORDED.get():
        return
    _append_dev_error(
        error_log_path,
        command=None,
        working_directory=working_directory or error_log_path.parent.parent,
        return_code=1,
        detail=message,
    )
    _DEV_FAILURE_RECORDED.set(True)


def _forward_dev_output(pipe, capture, output_stream) -> None:
    read_chunk = getattr(pipe, "read1", pipe.read)
    while chunk := read_chunk(8192):
        capture.write(chunk)
        try:
            output = getattr(output_stream, "buffer", None)
            if output is not None:
                output.write(chunk)
                output.flush()
            else:
                output_stream.write(chunk.decode("utf-8", errors="replace"))
                output_stream.flush()
        except (BrokenPipeError, OSError):
            # Keep draining the child pipe even if the terminal was closed.
            pass


def _run_dev_command(
    arguments: list[str],
    working_directory: Path,
) -> tuple[int, bytes, bytes]:
    with (
        tempfile.TemporaryFile(mode="w+b") as stdout_capture,
        tempfile.TemporaryFile(mode="w+b") as stderr_capture,
    ):
        child = subprocess.Popen(
            arguments,
            cwd=working_directory,
            stdout=subprocess.PIPE,
            stderr=subprocess.PIPE,
        )
        assert child.stdout is not None and child.stderr is not None
        readers = (
            (child.stdout, stdout_capture, sys.stdout, "mindgames-dev-stdout"),
            (child.stderr, stderr_capture, sys.stderr, "mindgames-dev-stderr"),
        )
        threads = [
            threading.Thread(
                target=_forward_dev_output,
                args=(pipe, capture, output_stream),
                name=name,
                daemon=True,
            )
            for pipe, capture, output_stream, name in readers
        ]
        for thread in threads:
            thread.start()
        return_code = child.wait()
        for thread in threads:
            thread.join()
        child.stdout.close()
        child.stderr.close()
        stdout_capture.seek(0)
        stderr_capture.seek(0)
        return return_code, stdout_capture.read(), stderr_capture.read()


def _run_command(arguments: list[str], working_directory: Path) -> None:
    arguments = _colorize_command(arguments)
    error_log_path = _ACTIVE_DEV_ERROR_LOG.get()
    if error_log_path is not None:
        try:
            return_code, stdout, stderr = _run_dev_command(arguments, working_directory)
        except OSError as error:
            detail = f"Could not start {arguments[0]}: {error}"
            _append_dev_error(
                error_log_path,
                command=arguments,
                working_directory=working_directory,
                return_code=1,
                detail=detail,
            )
            _DEV_FAILURE_RECORDED.set(True)
            _echo_error(detail)
            raise typer.Exit(code=1) from error
        if return_code:
            _append_dev_error(
                error_log_path,
                command=arguments,
                working_directory=working_directory,
                return_code=return_code,
                stdout=stdout,
                stderr=stderr,
            )
            _DEV_FAILURE_RECORDED.set(True)
            raise typer.Exit(code=return_code)
        return

    try:
        result = subprocess.run(arguments, cwd=working_directory, check=False)
    except OSError as error:
        typer.echo(f"Could not start {arguments[0]}: {error}", err=True)
        raise typer.Exit(code=1) from error
    if result.returncode:
        raise typer.Exit(code=result.returncode)


def _pip_is_available(working_directory: Path) -> bool:
    try:
        result = subprocess.run(
            [sys.executable, "-m", "pip", "--version"],
            cwd=working_directory,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
    except OSError:
        return False
    return result.returncode == 0


def _is_virtual_environment() -> bool:
    return sys.prefix != sys.base_prefix


def _ensure_pip(working_directory: Path) -> None:
    if _pip_is_available(working_directory):
        return
    if not _is_virtual_environment():
        _echo_dev_error(
            "pip is missing and this Python is not an isolated virtual environment. "
            "Use a Python 3.13 virtual environment with pip, then retry.",
            working_directory,
        )
        raise typer.Exit(code=1)

    _echo_status(
        "pip is missing from this virtual environment; restoring it with ensurepip...",
        color="yellow",
    )
    _run_command(
        [sys.executable, "-m", "ensurepip", "--upgrade"],
        working_directory,
    )
    if not _pip_is_available(working_directory):
        _echo_dev_error(
            "Could not restore pip with ensurepip; install pip in this virtual environment "
            "and retry.",
            working_directory,
        )
        raise typer.Exit(code=1)


def _ruff_is_available(working_directory: Path) -> bool:
    try:
        result = subprocess.run(
            [sys.executable, "-m", "ruff", "--version"],
            cwd=working_directory,
            stdout=subprocess.DEVNULL,
            stderr=subprocess.DEVNULL,
            check=False,
        )
    except OSError:
        return False
    return result.returncode == 0


def _configured_ruff_requirement(source_root: Path) -> str:
    with (source_root / "pyproject.toml").open("rb") as stream:
        project = tomllib.load(stream).get("project", {})
    dev_dependencies = project.get("optional-dependencies", {}).get("dev", [])
    for requirement in dev_dependencies:
        if isinstance(requirement, str) and requirement.strip().lower().startswith("ruff"):
            return requirement
    raise RuntimeError("Ruff is not declared in the project's dev dependencies")


def _ensure_ruff(source_root: Path) -> None:
    if _ruff_is_available(source_root):
        return
    if not _is_virtual_environment():
        _echo_dev_error(
            "Ruff is missing; refusing to install lint tools into system Python. "
            "Use a Python virtual environment with the project's dev tools installed.",
            source_root,
        )
        raise typer.Exit(code=1)
    try:
        requirement = _configured_ruff_requirement(source_root)
    except (OSError, RuntimeError, tomllib.TOMLDecodeError) as error:
        _echo_dev_error(
            f"Could not determine the configured Ruff requirement: {error}",
            source_root,
        )
        raise typer.Exit(code=1) from error

    _echo_status(
        "Ruff is missing; installing the configured lint tool in this virtual environment...",
        color="yellow",
    )
    _run_command(
        [sys.executable, "-m", "pip", "install", requirement],
        source_root,
    )
    if not _ruff_is_available(source_root):
        _echo_dev_error(
            "Ruff installation completed but the tool is still unavailable.",
            source_root,
        )
        raise typer.Exit(code=1)


def _run_safe_lint_fixer(source_root: Path) -> None:
    _ensure_ruff(source_root)
    _echo_status("Applying Ruff's safe lint fixes (unsafe fixes are not enabled)...")
    _run_command(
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
        source_root,
    )


def _find_rust_manifests(source_root: Path) -> list[Path]:
    source_code_root = source_root.parent
    manifests: list[Path] = []
    excluded_directories = {".git", ".Inspirations", ".venv", "target", "dist", "node_modules"}
    for directory, child_directories, files in os.walk(source_code_root):
        child_directories[:] = sorted(
            name
            for name in child_directories
            if name not in excluded_directories and not name.startswith(".")
        )
        if "Cargo.toml" in files:
            manifests.append(Path(directory) / "Cargo.toml")
    return sorted(manifests)


def _find_pico_park_manifest(manifests: list[Path]) -> Path | None:
    for manifest in manifests:
        try:
            with manifest.open("rb") as stream:
                package = tomllib.load(stream).get("package", {})
        except (OSError, tomllib.TOMLDecodeError):
            continue
        if isinstance(package, dict) and package.get("name") == PICO_PARK_PACKAGE_NAME:
            return manifest
    return None


def _build_rust_games(source_root: Path, *, release: bool) -> None:
    manifests = _find_rust_manifests(source_root)
    pico_park_manifest = _find_pico_park_manifest(manifests)
    if pico_park_manifest is None:
        _echo_dev_error(
            f"Required Cargo package {PICO_PARK_PACKAGE_NAME!r} was not found under "
            f"{source_root.parent}; cannot build and install Pico Park.",
            source_root,
        )
        raise typer.Exit(code=1)

    cargo = shutil.which("cargo")
    if cargo is None:
        _echo_dev_error(
            f"Cargo is required to compile {len(manifests)} Rust mini-game(s); "
            "install the Rust toolchain with rustup and retry.",
            source_root,
        )
        raise typer.Exit(code=1)

    profile = "release" if release else "dev"
    _echo_status(f"Compiling {len(manifests)} Rust mini-game(s) for the {profile} profile...")
    for manifest in manifests:
        arguments = [cargo, "build", "--all-targets", "--manifest-path", str(manifest)]
        if release:
            arguments.append("--release")
        else:
            arguments.extend(("--profile", "dev", "--verbose"))
        # Cargo keeps dev and release artifacts in separate target subdirectories;
        # never clean them so unchanged builds remain cached across mode switches.
        _run_command(arguments, manifest.parent)

    _echo_status(
        f"Installing Pico Park ({PICO_PARK_PACKAGE_NAME}) with Cargo's {profile} profile...",
        color="blue",
    )
    _run_command(
        [
            cargo,
            "install",
            "--path",
            str(pico_park_manifest.parent),
            "--locked",
            "--force",
            "--profile",
            profile,
            "--bin",
            PICO_PARK_PACKAGE_NAME,
        ],
        pico_park_manifest.parent,
    )


def _build_release_wheel() -> None:
    try:
        source_root = _find_source_root()
        _clear_dev_error_log(source_root)
        output_directory = source_root / "dist"
        output_directory.mkdir(parents=True, exist_ok=True)
    except (OSError, RuntimeError) as error:
        _echo_error(f"Build unavailable: {error}")
        raise typer.Exit(code=1) from error

    _echo_status(f"Building release wheel from {source_root}...")
    _ensure_pip(source_root)
    _run_safe_lint_fixer(source_root)
    _build_rust_games(source_root, release=True)
    _run_command(
        [
            sys.executable,
            "-m",
            "pip",
            "wheel",
            "--no-deps",
            "--wheel-dir",
            str(output_directory),
            ".",
        ],
        source_root,
    )
    _echo_status(f"Release wheel written under {output_directory}", color="green")


def _install_development_package() -> None:
    try:
        source_root = _find_source_root()
    except (OSError, RuntimeError) as error:
        working_directory = Path.cwd().resolve()
        _append_dev_error(
            _dev_error_log_path(working_directory),
            command=None,
            working_directory=working_directory,
            return_code=1,
            detail=f"Development install unavailable: {error}",
        )
        _echo_error(f"Development install unavailable: {error}")
        raise typer.Exit(code=1) from error

    error_log_token = _ACTIVE_DEV_ERROR_LOG.set(_dev_error_log_path(source_root))
    failure_recorded_token = _DEV_FAILURE_RECORDED.set(False)
    try:
        _ensure_pip(source_root)
        _echo_status("Installing the editable development package and developer tools...")
        _run_command(
            [sys.executable, "-m", "pip", "install", "--editable", ".[dev]"],
            source_root,
        )
        _run_safe_lint_fixer(source_root)
        _build_rust_games(source_root, release=False)
        _echo_status(
            "Development install ready; launch the interface with `mindgames run`.",
            color="green",
        )
    except BaseException as error:
        if not _DEV_FAILURE_RECORDED.get() and not isinstance(
            error,
            (KeyboardInterrupt, SystemExit),
        ):
            detail = str(error).strip() or (
                "Development workflow exited with code "
                f"{getattr(error, 'exit_code', 1)}"
            )
            _append_dev_error(
                _ACTIVE_DEV_ERROR_LOG.get() or _dev_error_log_path(source_root),
                command=None,
                working_directory=source_root,
                return_code=getattr(error, "exit_code", 1),
                detail=detail,
            )
        raise
    finally:
        _DEV_FAILURE_RECORDED.reset(failure_recorded_token)
        _ACTIVE_DEV_ERROR_LOG.reset(error_log_token)


@app.callback(invoke_without_command=True)
def main(
    context: typer.Context,
    build: bool = typer.Option(
        False,
        "--build",
        help="Apply safe fixes, build optimized Rust games, and create a Python wheel.",
    ),
    dev: bool = typer.Option(
        False,
        "--dev",
        help="Install editable, apply safe fixes, and build Rust games in verbose debug mode.",
    ),
) -> None:
    """Launch the interface or select a lint, Rust-game, and package workflow."""
    if build and dev:
        raise typer.BadParameter("--build and --dev are mutually exclusive")
    if (build or dev) and context.invoked_subcommand is not None:
        raise typer.BadParameter("--build and --dev cannot be combined with a command")
    if build:
        _build_release_wheel()
    elif dev:
        _install_development_package()
    elif context.invoked_subcommand is None:
        run()


if __name__ == "__main__":
    app()
