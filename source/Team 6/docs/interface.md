# Game plan

so obviously we are competing against the other teams and must therefore create the best architecture and 'interface' to both play mindball, and other minigames we add later.

We originally decided with Python as the language to use (it's extremely easy to use) and we are gonna stick with it. I am thinking using it as the language for the interface, with the games themselves being modular. That way we can have them be standalone if need be so AI can iteratively test them, and not just restart the interface everytime. (we can also include a CLI for the ai's to run the modular minigames, or add 'doctor' commands)

And the interface should be able to launch minigames made in python and rust for now, with other adaptors potentially added later

The interface will own headset connection management, data acquisition, multi-headset management, and reconnection. BrainFlow is the embedded, replaceable hardware backend; LSL is only an optional path for external or network EEG streams. The interface sends EEG data to games using TCP + MessagePack.

- EEG acquisition - BrainFlow (embedded, replaceable hardware backend)
- Optional EEG streaming - LSL (external or network sources)
- Wireless hardware - Prefer wireless USB dongles over the Wi-Fi Shield
- Four-headset compatibility and performance - Require hardware validation
- Language - Python 3.13
- Graphical Framework - PySide6
- UI - Qt Quick / QML
- Numerical Processing - NumPy
- Signal Processing - BrainFlow DataFilter + SciPy
- Interface-to-game - TCP + MessagePack
- Game launching - QProcess
- Database - SQLite (built-in sqlite3)
- CLI for AI - Typer
- EEG Graphs - Qt Graphs
- Testing - ruff + pytest
- Deployment - pyside6-deploy

1. Do market research and see if there are existing open source interfaces that we can look at for the best architecture
