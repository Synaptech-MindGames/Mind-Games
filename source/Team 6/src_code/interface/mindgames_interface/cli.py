"""Typer commands for launching and diagnosing the interface."""

from __future__ import annotations

import importlib.metadata
import platform
import sys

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


if __name__ == "__main__":
    app()
