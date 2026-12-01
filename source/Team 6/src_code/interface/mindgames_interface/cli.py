"""Typer commands for launching and diagnosing the interface."""

from __future__ import annotations

import importlib.metadata
import os
import platform
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

import typer

app = typer.Typer(help="Team 6's modular EEG interface")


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


def _run_command(arguments: list[str], working_directory: Path) -> None:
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
        typer.echo(
            "pip is missing and this Python is not an isolated virtual environment. "
            "Use a Python 3.13 virtual environment with pip, then retry.",
            err=True,
        )
        raise typer.Exit(code=1)

    typer.echo("pip is missing from this virtual environment; restoring it with ensurepip...")
    _run_command(
        [sys.executable, "-m", "ensurepip", "--upgrade"],
        working_directory,
    )
    if not _pip_is_available(working_directory):
        typer.echo(
            "Could not restore pip with ensurepip; install pip in this virtual environment "
            "and retry.",
            err=True,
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
        typer.echo(
            "Ruff is missing; refusing to install lint tools into system Python. "
            "Use a Python virtual environment with the project's dev tools installed.",
            err=True,
        )
        raise typer.Exit(code=1)
    try:
        requirement = _configured_ruff_requirement(source_root)
    except (OSError, RuntimeError, tomllib.TOMLDecodeError) as error:
        typer.echo(f"Could not determine the configured Ruff requirement: {error}", err=True)
        raise typer.Exit(code=1) from error

    typer.echo(
        "Ruff is missing; installing the configured lint tool in this virtual environment..."
    )
    _run_command(
        [sys.executable, "-m", "pip", "install", requirement],
        source_root,
    )
    if not _ruff_is_available(source_root):
        typer.echo("Ruff installation completed but the tool is still unavailable.", err=True)
        raise typer.Exit(code=1)


def _run_safe_lint_fixer(source_root: Path) -> None:
    _ensure_ruff(source_root)
    typer.echo("Applying Ruff's safe lint fixes (unsafe fixes are not enabled)...")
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


def _build_rust_games(source_root: Path, *, release: bool) -> None:
    manifests = _find_rust_manifests(source_root)
    if not manifests:
        typer.echo(f"No Rust mini-game Cargo manifests found under {source_root.parent}.")
        return
    cargo = shutil.which("cargo")
    if cargo is None:
        typer.echo(
            f"Cargo is required to compile {len(manifests)} Rust mini-game(s); "
            "install the Rust toolchain with rustup and retry.",
            err=True,
        )
        raise typer.Exit(code=1)

    profile = "release" if release else "dev"
    typer.echo(f"Compiling {len(manifests)} Rust mini-game(s) for the {profile} profile...")
    for manifest in manifests:
        arguments = [cargo, "build", "--all-targets", "--manifest-path", str(manifest)]
        if release:
            arguments.append("--release")
        else:
            arguments.extend(("--profile", "dev", "--verbose"))
        # Cargo keeps dev and release artifacts in separate target subdirectories;
        # never clean them so unchanged builds remain cached across mode switches.
        _run_command(arguments, manifest.parent)


def _build_release_wheel() -> None:
    try:
        source_root = _find_source_root()
        output_directory = source_root / "dist"
        output_directory.mkdir(parents=True, exist_ok=True)
    except (OSError, RuntimeError) as error:
        typer.echo(f"Build unavailable: {error}", err=True)
        raise typer.Exit(code=1) from error

    typer.echo(f"Building release wheel from {source_root}...")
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
    typer.echo(f"Release wheel written under {output_directory}")


def _install_development_package() -> None:
    try:
        source_root = _find_source_root()
    except (OSError, RuntimeError) as error:
        typer.echo(f"Development install unavailable: {error}", err=True)
        raise typer.Exit(code=1) from error

    _ensure_pip(source_root)
    typer.echo("Installing the editable development package and developer tools...")
    _run_command(
        [sys.executable, "-m", "pip", "install", "--editable", ".[dev]"],
        source_root,
    )
    _run_safe_lint_fixer(source_root)
    _build_rust_games(source_root, release=False)
    typer.echo("Development install ready; launch the interface with `mindgames run`.")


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
