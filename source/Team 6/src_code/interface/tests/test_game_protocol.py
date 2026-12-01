from __future__ import annotations

import socket
import threading

import pytest

from mindgames_interface.game_host import GameHost
from mindgames_interface.game_protocol import FrameDecoder, encode_frame


def test_decoder_handles_split_and_coalesced_frames() -> None:
    first = {"version": 1, "type": "hello", "token": "abc"}
    second = {"version": 1, "type": "eeg_snapshot", "channels": [1.0, 2.0]}
    payload = encode_frame(first) + encode_frame(second)
    decoder = FrameDecoder()

    assert decoder.feed(payload[:3]) == []
    assert decoder.feed(payload[3:8]) == []
    assert decoder.feed(payload[8:]) == [first, second]


def test_decoder_rejects_oversized_and_unsupported_frames() -> None:
    decoder = FrameDecoder(max_frame_bytes=16)
    with pytest.raises(ValueError, match="frame length"):
        decoder.feed((17).to_bytes(4, "big"))
    with pytest.raises(ValueError, match="version 1"):
        encode_frame({"version": 2, "type": "hello"})


def test_game_host_authenticates_loopback_client_and_sends_messages() -> None:
    received = []
    connected = threading.Event()

    def on_message(message):
        received.append(message)
        if message.get("type") == "connected":
            connected.set()

    host = GameHost(on_message)
    port, token = host.start()
    client = socket.create_connection(("127.0.0.1", port), timeout=2)
    client.settimeout(2)
    try:
        client.sendall(encode_frame({"version": 1, "type": "hello", "token": token}))
        assert connected.wait(2)
        outgoing = [
            {"version": 1, "type": "eeg_snapshot", "channels": [0.5]},
            {
                "version": 1,
                "type": "task_action",
                "task": "mindball",
                "action": "noop",
                "status": "abstained",
            },
        ]
        assert all(host.send_message(message) for message in outgoing)
        decoder = FrameDecoder()
        received_frames = []
        while len(received_frames) < len(outgoing):
            received_frames.extend(decoder.feed(client.recv(4096)))
        assert received_frames == outgoing
    finally:
        client.close()
        host.stop()


def test_game_host_does_not_send_before_token_authentication() -> None:
    host = GameHost(lambda _message: None)
    port, _token = host.start()
    client = socket.create_connection(("127.0.0.1", port), timeout=2)
    try:
        assert host.send_message({"version": 1, "type": "eeg_snapshot"}) is False
    finally:
        client.close()
        host.stop()
