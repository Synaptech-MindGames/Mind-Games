@echo off
setlocal EnableExtensions

for %%I in ("%~dp0interface") do set "INTERFACE_DIR=%%~fI"
if not exist "%INTERFACE_DIR%\pyproject.toml" (
    echo Team 6 interface checkout not found: %INTERFACE_DIR% 1>&2
    exit /b 1
)

set "PYTHON_EXE="
where py.exe >nul 2>&1
if not errorlevel 1 (
    for /f "delims=" %%P in ('py -3.13 -c "import sys; print(sys.executable)" 2^>nul') do set "PYTHON_EXE=%%P"
)
if not defined PYTHON_EXE (
    echo Python 3.13 is required. Install Python 3.13 with the Windows Python Launcher, then rerun this script. 1>&2
    exit /b 1
)

"%PYTHON_EXE%" -c "import sys; raise SystemExit(0 if sys.version_info[:2] == (3, 13) else 1)" >nul 2>&1
if errorlevel 1 (
    echo This script requires Python 3.13. 1>&2
    exit /b 1
)

"%PYTHON_EXE%" -m pipx --version >nul 2>&1
if errorlevel 1 (
    echo Installing pipx for the current user...
    "%PYTHON_EXE%" -m pip install --user --upgrade pipx
    if errorlevel 1 (
        echo Could not install pipx. Check Python/pip access and retry. 1>&2
        exit /b 1
    )
)

"%PYTHON_EXE%" -m pipx ensurepath --force
if errorlevel 1 (
    echo Could not add pipx's application directory to your user PATH. 1>&2
    exit /b 1
)

"%PYTHON_EXE%" -m pipx install --python "%PYTHON_EXE%" --editable --force "%INTERFACE_DIR%"
if errorlevel 1 (
    echo Could not install the Team 6 mindgames command. 1>&2
    exit /b 1
)

set "PIPX_BIN_DIR="
for /f "delims=" %%P in ('"%PYTHON_EXE%" -m pipx environment --value PIPX_BIN_DIR 2^>nul') do set "PIPX_BIN_DIR=%%P"
if not defined PIPX_BIN_DIR (
    echo Could not determine pipx's application directory. 1>&2
    exit /b 1
)

rem ensurepath updates the persistent user PATH; prepend it here for immediate use.
set "PATH=%PIPX_BIN_DIR%;%PATH%"
set "MINDGAMES_SOURCE_ROOT=%INTERFACE_DIR%"
cd /d "%INTERFACE_DIR%"
if errorlevel 1 (
    echo Could not open the Team 6 interface checkout. 1>&2
    exit /b 1
)

where mindgames >nul 2>&1
if errorlevel 1 (
    echo mindgames was installed, but its executable is not available in PATH: %PIPX_BIN_DIR% 1>&2
    exit /b 1
)

mindgames --build
if errorlevel 1 exit /b %errorlevel%
echo mindgames wheel built successfully.
exit /b 0
