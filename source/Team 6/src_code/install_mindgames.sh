#!/usr/bin/env bash
set -Eeuo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
INTERFACE_DIR="$SCRIPT_DIR/interface"
PYTHON="${PYTHON:-python3.13}"

if [[ ! -f "$INTERFACE_DIR/pyproject.toml" ]]; then
    echo "Team 6 interface checkout not found: $INTERFACE_DIR" >&2
    exit 1
fi

if ! command -v "$PYTHON" >/dev/null 2>&1; then
    echo "Python 3.13 is required. Install Python 3.13, then rerun this script." >&2
    exit 1
fi

if ! "$PYTHON" -c 'import sys; raise SystemExit(0 if sys.version_info[:2] == (3, 13) else 1)'; then
    echo "This script requires Python 3.13; found: $("$PYTHON" --version 2>&1)" >&2
    exit 1
fi

PYTHON_EXE="$("$PYTHON" -c 'import sys; print(sys.executable)')"
if ! "$PYTHON_EXE" -m pipx --version >/dev/null 2>&1; then
    echo "Installing pipx for the current user..."
    if ! "$PYTHON_EXE" -m pip install --user --upgrade pipx; then
        echo "Could not install pipx. Check Python/pip access and retry." >&2
        exit 1
    fi
fi

if ! "$PYTHON_EXE" -m pipx ensurepath --force; then
    echo "Could not add pipx's application directory to your user PATH." >&2
    exit 1
fi

if ! "$PYTHON_EXE" -m pipx install --python "$PYTHON_EXE" --editable --force "$INTERFACE_DIR"; then
    echo "Could not install the Team 6 mindgames command." >&2
    exit 1
fi

PIPX_BIN_DIR="$("$PYTHON_EXE" -m pipx environment --value PIPX_BIN_DIR)"
if [[ -z "$PIPX_BIN_DIR" ]]; then
    echo "Could not determine pipx's application directory." >&2
    exit 1
fi

# ensurepath updates persistent shell configuration; prepend it here as well so this
# script can run mindgames immediately without requiring a new terminal.
export PATH="$PIPX_BIN_DIR:$PATH"
export MINDGAMES_SOURCE_ROOT="$INTERFACE_DIR"
cd "$INTERFACE_DIR"

if ! command -v mindgames >/dev/null 2>&1; then
    echo "mindgames was installed, but its executable is not available in PATH: $PIPX_BIN_DIR" >&2
    exit 1
fi

mindgames --build
