# SPDX-License-Identifier: GPL-3.0-or-later
"""Messages to the launcher on stdout: u32 length (little endian), then one byte for the kind and the rest.

  J   a JSON object: { t: prepare | starting | ready | cursor | edited | clip | failed | closed, ... }
  F   a part of the picture: u16 x, y, w, h of the part and W, H of the whole in pixels, then the part as a PNG or JPEG file
"""
import json
import os
import struct
import sys
import threading


class Wire:
    def __init__(self):
        # a print() of the editor must not end up between two messages
        self._out = os.fdopen(os.dup(1), 'wb', buffering=0)
        if sys.platform == 'win32':
            import msvcrt
            msvcrt.setmode(self._out.fileno(), os.O_BINARY)
        os.dup2(2, 1)
        sys.stdout = sys.stderr
        self._lock = threading.Lock()

    def _send(self, kind, body):
        data = memoryview(struct.pack('<Ic', len(body) + 1, kind) + body)
        with self._lock:
            try:
                while data:
                    data = data[self._out.write(data):]
            except OSError:     # the launcher is gone; the end of stdin closes the editor
                pass

    def message(self, **m):
        self._send(b'J', json.dumps(m).encode())

    def picture(self, x, y, w, h, whole_w, whole_h, image):
        self._send(b'F', struct.pack('<6H', x, y, w, h, whole_w, whole_h) + image)
