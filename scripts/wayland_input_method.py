#!/usr/bin/env python3
"""An input method on a wlroots compositor (sway): `zwp_input_method_v2`,
spoken over the Wayland socket in plain Python (no pywayland), as
`wayland_keyboard.VirtualKeyboard` speaks its keyboard. It sees what the
focused client tells its text input (`zwp_text_input_v3`), as Fcitx5 or
IBus would: whether it is active, the text around its caret, why that text
changed, and its content type; and it composes, commits and deletes there
as an input method does. A compositor takes one input method a seat: none
other may run beside it.

    im = InputMethod(os.environ["XDG_RUNTIME_DIR"], "wayland-1")
    im.wait(lambda state: state["active"], 5)
    im.preedit("ni", 2, 2)
    im.commit_string("你")
    im.delete_surrounding(3, 0)
    im.wait(lambda state: state["surrounding"] == ("你好", 6, 6), 5)
"""
import os
import socket
import struct
import threading
import time

# Requests and events by opcode, from the protocols' XML.
DISPLAY_SYNC, DISPLAY_GET_REGISTRY = 0, 1
REGISTRY_BIND = 0
GET_INPUT_METHOD = 0
ACTIVATE, DEACTIVATE, SURROUNDING_TEXT, TEXT_CHANGE_CAUSE, CONTENT_TYPE, DONE, UNAVAILABLE = range(7)
COMMIT_STRING, SET_PREEDIT_STRING, DELETE_SURROUNDING_TEXT, COMMIT = range(4)
# zwp_text_input_v3's content purposes and hints, by name.
PURPOSES = ["normal", "alpha", "digits", "number", "phone", "url", "email", "name", "password",
            "pin", "date", "time", "datetime", "terminal"]
HINTS = ["completion", "spellcheck", "auto_capitalization", "lowercase", "uppercase", "titlecase",
         "hidden_text", "sensitive_data", "latin", "multiline"]


def _string(text):
    data = text.encode() + b"\0"
    return struct.pack("<I", len(data)) + data + b"\0" * (-len(data) % 4)


def _read_string(body, at):
    length, = struct.unpack_from("<I", body, at)
    text = body[at + 4:at + 4 + max(length - 1, 0)].decode(errors="replace")
    return text, at + 4 + length + (-length % 4)


def hints(mask):
    """The names of the hints set in `mask`."""
    return [name for bit, name in enumerate(HINTS) if mask & (1 << bit)]


class InputMethod:
    def __init__(self, runtime_dir, display):
        self.socket = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.socket.connect(os.path.join(runtime_dir, display))
        self.buffer = b""
        self.next_id = 2
        self.lock = threading.Condition()
        # What the client has told it, as of its last `done`.
        self.state = {"active": False, "surrounding": None, "cause": None, "content_type": None}
        self.pending = {}
        # Each `done`, with the state it made: what a probe reads afterwards.
        self.history = []
        self.serial = 0
        self.unavailable = False
        registry = self._new_id()
        self._send(1, DISPLAY_GET_REGISTRY, struct.pack("<I", registry))
        done = self._new_id()
        self._send(1, DISPLAY_SYNC, struct.pack("<I", done))
        manager = seat = None
        while True:
            sender, opcode, body = self._event()
            if sender == registry and opcode == 0:
                name, = struct.unpack_from("<I", body)
                interface, at = _read_string(body, 4)
                version, = struct.unpack_from("<I", body, at)
                if interface == "zwp_input_method_manager_v2" and manager is None:
                    manager = self._new_id()
                    self._send(registry, REGISTRY_BIND, struct.pack("<I", name) + _string(interface)
                               + struct.pack("<II", 1, manager))
                elif interface == "wl_seat" and seat is None:
                    seat = self._new_id()
                    self._send(registry, REGISTRY_BIND, struct.pack("<I", name) + _string(interface)
                               + struct.pack("<II", min(version, 7), seat))
            elif sender == done:
                break
            elif sender == 1 and opcode == 0:
                raise RuntimeError("Wayland protocol error: " + body.hex())
        if manager is None or seat is None:
            raise RuntimeError("the compositor has no zwp_input_method_manager_v2 or seat")
        self.input_method = self._new_id()
        self._send(manager, GET_INPUT_METHOD, struct.pack("<II", seat, self.input_method))
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()

    def _new_id(self):
        self.next_id += 1
        return self.next_id - 1

    def _send(self, sender, opcode, body=b""):
        self.socket.sendall(struct.pack("<II", sender, (8 + len(body)) << 16 | opcode) + body)

    def _event(self):
        while len(self.buffer) < 8 or len(self.buffer) < (struct.unpack_from("<I", self.buffer, 4)[0] >> 16):
            data = self.socket.recv(4096)
            if not data:
                raise RuntimeError("the compositor closed the connection")
            self.buffer += data
        sender, word = struct.unpack_from("<II", self.buffer)
        size = word >> 16
        body, self.buffer = self.buffer[8:size], self.buffer[size:]
        return sender, word & 0xFFFF, body

    def _read(self):
        while True:
            try:
                sender, opcode, body = self._event()
            except (OSError, RuntimeError):
                return
            if sender == 1 and opcode == 0:
                raise RuntimeError("Wayland protocol error: " + body.hex())
            if sender != self.input_method:
                continue
            with self.lock:
                if opcode == ACTIVATE:
                    # A new activation starts from nothing (the protocol's
                    # reset): what comes before its done is all there is.
                    self.pending = {"active": True, "surrounding": None, "cause": None, "content_type": None}
                elif opcode == DEACTIVATE:
                    self.pending["active"] = False
                elif opcode == SURROUNDING_TEXT:
                    text, at = _read_string(body, 0)
                    cursor, anchor = struct.unpack_from("<II", body, at)
                    self.pending["surrounding"] = (text, cursor, anchor)
                elif opcode == TEXT_CHANGE_CAUSE:
                    self.pending["cause"], = struct.unpack_from("<I", body)
                elif opcode == CONTENT_TYPE:
                    hint, purpose = struct.unpack_from("<II", body)
                    self.pending["content_type"] = (hint, PURPOSES[purpose] if purpose < len(PURPOSES) else purpose)
                elif opcode == DONE:
                    self.serial += 1
                    self.state = {**self.state, **self.pending}
                    self.pending = {}
                    self.history.append(dict(self.state, at=time.monotonic()))
                elif opcode == UNAVAILABLE:
                    self.unavailable = True
                self.lock.notify_all()

    def wait(self, check, seconds, what="the input method's state"):
        """The state once `check(state)` holds, `seconds` at most."""
        deadline = time.monotonic() + seconds
        with self.lock:
            while not check(self.state):
                if self.unavailable:
                    raise RuntimeError("another input method has the seat")
                left = deadline - time.monotonic()
                if left <= 0:
                    raise AssertionError(f"{what} never came; last {self.state!r}")
                self.lock.wait(left)
            return dict(self.state)

    def _commit(self):
        with self.lock:
            serial = self.serial
        self._send(self.input_method, COMMIT, struct.pack("<I", serial))

    def commit_string(self, text):
        """Insert `text` at the caret, replacing the preedit."""
        self._send(self.input_method, COMMIT_STRING, _string(text))
        self._commit()

    def preedit(self, text, cursor_begin=-1, cursor_end=-1):
        """Show `text` as the preedit, its caret at those bytes (-1: none)."""
        self._send(self.input_method, SET_PREEDIT_STRING, _string(text) + struct.pack("<ii", cursor_begin, cursor_end))
        self._commit()

    def delete_surrounding(self, before, after):
        """Delete `before` bytes before the caret and `after` after it."""
        self._send(self.input_method, DELETE_SURROUNDING_TEXT, struct.pack("<II", before, after))
        self._commit()

    def close(self):
        self.socket.close()
