"""Loopback-only, one-client TCP host used by launched mini-games."""

from __future__ import annotations

import secrets
import socket
import threading
from collections.abc import Callable
from typing import Any

from .game_protocol import FrameDecoder, encode_frame


class GameHost:
    def __init__(self, on_message: Callable[[dict[str, Any]], None]) -> None:
        self._on_message = on_message
        self._listener: socket.socket | None = None
        self._connection: socket.socket | None = None
        self._thread: threading.Thread | None = None
        self._stop = threading.Event()
        self._lock = threading.Lock()
        self._authenticated = False
        self.token = ""
        self.port = 0

    def start(self) -> tuple[int, str]:
        if self._listener is not None:
            raise RuntimeError("game host is already running")
        listener = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        listener.bind(("127.0.0.1", 0))
        listener.listen(1)
        listener.settimeout(0.2)
        self._listener = listener
        self.port = int(listener.getsockname()[1])
        self.token = secrets.token_urlsafe(24)
        self._stop.clear()
        self._thread = threading.Thread(target=self._accept_loop, name="game-bridge", daemon=True)
        self._thread.start()
        return self.port, self.token

    def _accept_loop(self) -> None:
        listener = self._listener
        if listener is None:
            return
        while not self._stop.is_set():
            try:
                connection, _ = listener.accept()
            except TimeoutError:
                continue
            except OSError:
                break
            connection.settimeout(0.2)
            with self._lock:
                if self._connection is not None:
                    connection.close()
                    continue
                self._connection = connection
                self._authenticated = False
            self._read_loop(connection)
            with self._lock:
                if self._connection is connection:
                    self._connection = None
                self._authenticated = False
            try:
                connection.close()
            except OSError:
                pass

    def _read_loop(self, connection: socket.socket) -> None:
        decoder = FrameDecoder()
        authenticated = False
        while not self._stop.is_set():
            try:
                data = connection.recv(4096)
            except TimeoutError:
                continue
            except OSError:
                break
            if not data:
                break
            try:
                messages = decoder.feed(data)
            except ValueError:
                break
            for message in messages:
                if not authenticated:
                    if message.get("type") != "hello" or message.get("token") != self.token:
                        return
                    authenticated = True
                    with self._lock:
                        self._authenticated = True
                    self._on_message({"version": 1, "type": "connected"})
                    continue
                self._on_message(message)

    def send_message(self, message: dict[str, Any]) -> bool:
        frame = encode_frame(message)
        with self._lock:
            connection = self._connection
            if connection is None or not self._authenticated:
                return False
            try:
                connection.sendall(frame)
            except OSError:
                self._connection = None
                return False
        return True

    def stop(self) -> None:
        self._stop.set()
        with self._lock:
            connection = self._connection
            self._connection = None
            self._authenticated = False
        for sock in (connection, self._listener):
            if sock is not None:
                try:
                    sock.shutdown(socket.SHUT_RDWR)
                except OSError:
                    pass
                try:
                    sock.close()
                except OSError:
                    pass
        self._listener = None
        if self._thread is not None and self._thread is not threading.current_thread():
            self._thread.join(timeout=1.0)
        self._thread = None
