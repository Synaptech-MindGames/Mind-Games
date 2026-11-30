from __future__ import annotations

import sqlite3

from mindgames_interface.session_store import SessionStore


def test_session_store_persists_metadata_only(tmp_path) -> None:
    path = tmp_path / "sessions.sqlite3"
    store = SessionStore(path)
    session_id = store.start_session("replay.csv")
    store.end_session(session_id)

    with sqlite3.connect(path) as connection:
        rows = connection.execute(
            "SELECT id, source, started_at, ended_at FROM sessions"
        ).fetchall()
        columns = [row[1] for row in connection.execute("PRAGMA table_info(sessions)")]

    assert len(rows) == 1
    assert rows[0][0] == session_id
    assert rows[0][1] == "replay.csv"
    assert rows[0][2]
    assert rows[0][3]
    assert columns == ["id", "source", "started_at", "ended_at"]
