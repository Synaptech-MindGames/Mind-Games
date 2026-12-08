#!/usr/bin/env bash

_mg_sourced=0
if (return 0 2>/dev/null); then
    _mg_sourced=1
fi

_mg_install() {
    local script_path script_dir interface_dir python_command python_exe pipx_bin_dir
    local pipx_list_json pipx_python_version
    local -a pipx_command
    python_command="${PYTHON:-python3.13}"

    if [ -f "$PWD/interface/pyproject.toml" ]; then
        script_dir="$PWD"
        script_path="$script_dir/install_mindgames.sh"
    else
        if [ -n "${BASH_VERSION:-}" ]; then
            script_path="${BASH_SOURCE[0]}"
        elif [ -n "${ZSH_VERSION:-}" ]; then
            script_path="${(%):-%x}"
        else
            script_path="$0"
        fi
        if ! script_dir="$(CDPATH= cd "$(dirname "$script_path")" && pwd -P)"; then
            echo "Could not determine the Team 6 source directory." >&2
            return 1
        fi
    fi

    interface_dir="$script_dir/interface"
    if [ ! -f "$interface_dir/pyproject.toml" ]; then
        echo "Team 6 interface checkout not found: $interface_dir" >&2
        return 1
    fi

    if ! command -v "$python_command" >/dev/null 2>&1; then
        echo "Python 3.13 is required. Install Python 3.13, then rerun this script." >&2
        return 1
    fi
    if ! "$python_command" -c 'import sys; raise SystemExit(0 if sys.version_info[:2] == (3, 13) else 1)'; then
        echo "This script requires Python 3.13; found: $("$python_command" --version 2>&1)" >&2
        return 1
    fi

    if ! python_exe="$("$python_command" -c 'import sys; print(sys.executable)')"; then
        echo "Could not determine the Python 3.13 executable." >&2
        return 1
    fi
    if "$python_exe" -m pipx --version >/dev/null 2>&1; then
        pipx_command=("$python_exe" -m pipx)
    elif command -v pipx >/dev/null 2>&1; then
        pipx_command=(pipx)
    elif command -v brew >/dev/null 2>&1; then
        echo "Installing pipx with Homebrew..."
        if ! brew install pipx; then
            echo "Could not install pipx with Homebrew." >&2
            return 1
        fi
        if ! command -v pipx >/dev/null 2>&1; then
            echo "Homebrew installed pipx, but it is not available in PATH." >&2
            return 1
        fi
        pipx_command=(pipx)
    else
        echo "pipx is required. Install it with your package manager, then rerun this script." >&2
        return 1
    fi

    if ! "${pipx_command[@]}" ensurepath --force; then
        echo "Could not add pipx's application directory to your user PATH." >&2
        return 1
    fi
    if ! pipx_list_json="$("${pipx_command[@]}" list --json)"; then
        echo "Could not inspect pipx installations." >&2
        return 1
    fi
    if ! pipx_python_version="$(
        printf '%s' "$pipx_list_json" | "$python_exe" -c '
import json
import sys

metadata = json.load(sys.stdin).get("venvs", {}).get("mindgames-team6-interface")
if metadata is None:
    print("not-installed")
else:
    print(metadata.get("metadata", {}).get("python_version", "unknown"))
'
    )"; then
        echo "Could not identify the Python version for the installed mindgames package." >&2
        return 1
    fi

    # pipx ignores --python with --force on existing environments.
    case "$pipx_python_version" in
        "Python 3.13."*)
            if ! "${pipx_command[@]}" install --editable --force "$interface_dir"; then
                echo "Could not refresh the Team 6 mindgames installation." >&2
                return 1
            fi
            ;;
        "not-installed")
            if ! "${pipx_command[@]}" install --python "$python_exe" --editable "$interface_dir"; then
                echo "Could not install the Team 6 mindgames command." >&2
                return 1
            fi
            ;;
        *)
            if ! "${pipx_command[@]}" reinstall mindgames-team6-interface --python "$python_exe"; then
                echo "Could not reinstall the Team 6 interface with Python 3.13." >&2
                return 1
            fi
            if ! "${pipx_command[@]}" install --editable --force "$interface_dir"; then
                echo "Could not refresh the Team 6 mindgames installation." >&2
                return 1
            fi
            ;;
    esac
    if ! pipx_bin_dir="$("${pipx_command[@]}" environment --value PIPX_BIN_DIR)"; then
        echo "Could not determine pipx's application directory." >&2
        return 1
    fi
    if [ -z "$pipx_bin_dir" ]; then
        echo "pipx returned an empty application directory." >&2
        return 1
    fi

    # ensurepath updates persistent shell configuration; export also refreshes this
    # shell when the script is sourced, so mindgames is immediately available.
    export PATH="$pipx_bin_dir:$PATH"
    export MINDGAMES_SOURCE_ROOT="$interface_dir"
    if ! command -v mindgames >/dev/null 2>&1; then
        echo "mindgames was installed, but is not available in PATH: $pipx_bin_dir" >&2
        return 1
    fi
    if ! (cd "$interface_dir" && mindgames --build); then
        echo "mindgames --build failed." >&2
        return 1
    fi

    if [ "$_mg_sourced" -eq 1 ]; then
        echo "PATH refreshed in the current shell; you can now run mindgames here."
    else
        printf 'User PATH updated. To refresh this active shell, run: source "%s"\n' "$script_path"
    fi
}

_mg_install
_mg_status=$?
unset -f _mg_install
if [ "$_mg_sourced" -eq 1 ]; then
    unset _mg_sourced
    return "$_mg_status"
fi
unset _mg_sourced
exit "$_mg_status"
