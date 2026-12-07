#!/usr/bin/env python3
"""Minimal WebSocket handshake + opening-frame check for crates/host-web.

Run inside WSL after starting the host (see ws-smoke.sh):

    VRCX0_WEB_TOKEN=... VRCX0_WEB_PORT=8792 python3 crates/host-web/ws-check.py
"""
import base64
import json
import os
import socket
import struct
import sys

HOST = "127.0.0.1"
PORT = int(os.environ.get("VRCX0_WEB_PORT", "8792"))
TOKEN = os.environ["VRCX0_WEB_TOKEN"]
PREFIX = "vrcx0.web.token."

# Frames the host sends right after the upgrade, in the order the frontend
# needs them (see `opening_frames` in crates/host-web/src/events.rs).
EXPECTED_OPENING = [
    "webHostHello",
    "authenticatedSessionProjection",
    "privacyLockState",
    "authenticatedRuntimePhase",
    "realtimeProjectionSync",
    "realtimeFriendProjection",
]


def handshake(extra_headers):
    key = base64.b64encode(os.urandom(16)).decode()
    lines = [
        "GET /api/events HTTP/1.1",
        f"Host: {HOST}:{PORT}",
        "Connection: Upgrade",
        "Upgrade: websocket",
        "Sec-WebSocket-Version: 13",
        f"Sec-WebSocket-Key: {key}",
    ] + extra_headers
    sock = socket.create_connection((HOST, PORT), timeout=5)
    sock.sendall(("\r\n".join(lines) + "\r\n\r\n").encode())
    buf = b""
    while b"\r\n\r\n" not in buf:
        chunk = sock.recv(4096)
        if not chunk:
            break
        buf += chunk
    head, _, rest = buf.partition(b"\r\n\r\n")
    return sock, head.decode(errors="replace"), rest


class FrameReader:
    """Buffers the socket so frames split across reads still parse."""

    def __init__(self, sock, pending=b""):
        self.sock = sock
        self.data = pending

    def _need(self, size):
        while len(self.data) < size:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise EOFError("socket closed")
            self.data += chunk

    def read(self):
        self._need(2)
        b0, b1 = self.data[0], self.data[1]
        length = b1 & 0x7F
        offset = 2
        if length == 126:
            self._need(4)
            length = struct.unpack(">H", self.data[2:4])[0]
            offset = 4
        elif length == 127:
            self._need(10)
            length = struct.unpack(">Q", self.data[2:10])[0]
            offset = 10
        self._need(offset + length)
        payload = self.data[offset : offset + length]
        self.data = self.data[offset + length :]
        return b0 & 0x0F, payload.decode(errors="replace")


def case(name, headers, expect_status):
    try:
        sock, head, rest = handshake(headers)
    except Exception as error:  # noqa: BLE001
        print(f"{name}: connect failed: {error}")
        return
    status = head.splitlines()[0] if head else "(empty)"
    ok = expect_status in status
    print(f"{name}: {status} -> {'OK' if ok else 'FAIL'}")
    if not ok or "101" not in status:
        sock.close()
        return

    reader = FrameReader(sock, rest)
    names = []
    for index in range(len(EXPECTED_OPENING)):
        try:
            opcode, payload = reader.read()
        except Exception as error:  # noqa: BLE001
            print(f"  frame {index} read failed: {error}")
            break
        try:
            frame = json.loads(payload)
            event = frame.get("event")
        except json.JSONDecodeError:
            print(f"  frame {index} is not JSON: {payload[:120]}")
            break
        names.append(event)
        print(f"  frame {index} opcode={opcode} event={event} bytes={len(payload)}")
        if event == "authenticatedRuntimePhase":
            phase = frame.get("payload") or {}
            print(
                "    phase={phase} runId={run} transport={transport}".format(
                    phase=phase.get("phase"),
                    run=phase.get("runId"),
                    transport=(phase.get("realtimeTransport") or {}).get("generation"),
                )
            )
        elif event == "privacyLockState":
            lock = frame.get("payload") or {}
            print(
                "    revision={rev} userId={user} locked={locked} hasPassword={pwd}".format(
                    rev=lock.get("revision"),
                    user=lock.get("userId"),
                    locked=lock.get("locked"),
                    pwd=lock.get("hasPassword"),
                )
            )
        elif event == "realtimeFriendProjection":
            projection = frame.get("payload") or {}
            print(
                "    generation={gen} baselineRevision={rev} patches={count}".format(
                    gen=projection.get("generation"),
                    rev=projection.get("baselineRevision"),
                    count=len(projection.get("patches") or []),
                )
            )
    if names and names[0] != "webHostHello":
        print(f"  FAIL: first frame is {names[0]}, expected webHostHello")
    elif names == EXPECTED_OPENING:
        print("  opening frame order OK")
    elif names:
        print(f"  opening frames: {names}")
    sock.close()


case("no token", [], "401")
case("bad token", [f"Sec-WebSocket-Protocol: vrcx0.web.v1, {PREFIX}wrong"], "401")
case(
    "subprotocol token",
    [f"Sec-WebSocket-Protocol: vrcx0.web.v1, {PREFIX}{TOKEN}"],
    "101",
)
case("bearer header", [f"Authorization: Bearer {TOKEN}"], "101")
sys.exit(0)
