"""Tiny subprocess client used to smoke-test the documented game protocol."""

from __future__ import annotations

import os
import socket
import time

from ..game_protocol import FrameDecoder, encode_frame


def main() -> int:
    host = os.environ.get("MINDGAMES_HOST", "127.0.0.1")
    port = int(os.environ["MINDGAMES_PORT"])
    token = os.environ["MINDGAMES_TOKEN"]
    with socket.create_connection((host, port), timeout=5.0) as connection:
        connection.settimeout(0.5)
        connection.sendall(encode_frame({"version": 1, "type": "hello", "token": token}))
        decoder = FrameDecoder()
        while True:
            try:
                data = connection.recv(4096)
            except TimeoutError:
                continue
            if not data:
                return 0
            for message in decoder.feed(data):
                if message.get("type") == "eeg_snapshot":
                    channels = message.get("channels", [])
                    print(
                        f"EEG snapshot {message.get('sample_count')} · "
                        f"{len(channels)} channels · {message.get('band_powers', {})}",
                        flush=True,
                    )
                elif message.get("type") == "stop":
                    return 0
            time.sleep(0.01)


if __name__ == "__main__":
    raise SystemExit(main())
