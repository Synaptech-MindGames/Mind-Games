"""Length-prefixed MessagePack framing for local Python/Rust mini-games."""

from __future__ import annotations

import struct
from collections.abc import Mapping
from typing import Any

import msgpack

MAX_FRAME_BYTES = 1_048_576


def encode_frame(message: Mapping[str, Any]) -> bytes:
    if message.get("version") != 1:
        raise ValueError("game messages must declare protocol version 1")
    payload = msgpack.packb(dict(message), use_bin_type=True)
    if not payload or len(payload) > MAX_FRAME_BYTES:
        raise ValueError(f"message payload must be between 1 and {MAX_FRAME_BYTES} bytes")
    return struct.pack("!I", len(payload)) + payload


class FrameDecoder:
    """Incrementally decode TCP packets, including split and coalesced frames."""

    def __init__(self, max_frame_bytes: int = MAX_FRAME_BYTES) -> None:
        if max_frame_bytes <= 0 or max_frame_bytes > MAX_FRAME_BYTES:
            raise ValueError(f"max_frame_bytes must be in 1..{MAX_FRAME_BYTES}")
        self.max_frame_bytes = max_frame_bytes
        self._buffer = bytearray()

    def feed(self, data: bytes) -> list[dict[str, Any]]:
        self._buffer.extend(data)
        messages: list[dict[str, Any]] = []
        while len(self._buffer) >= 4:
            length = struct.unpack("!I", self._buffer[:4])[0]
            if length == 0 or length > self.max_frame_bytes:
                self._buffer.clear()
                raise ValueError(f"invalid MessagePack frame length: {length}")
            if len(self._buffer) < 4 + length:
                break
            payload = bytes(self._buffer[4 : 4 + length])
            del self._buffer[: 4 + length]
            try:
                message = msgpack.unpackb(payload, raw=False, strict_map_key=False)
            except (msgpack.UnpackException, ValueError) as error:
                raise ValueError("invalid MessagePack frame") from error
            if not isinstance(message, dict) or message.get("version") != 1:
                raise ValueError("invalid or unsupported game protocol message")
            messages.append(message)
        return messages
