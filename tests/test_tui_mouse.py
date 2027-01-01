"""Exercise terminal mouse reporting and incremental redraws on a real PTY.

Run with python3 tests/test_tui_mouse.py /path/to/turbine
"""
import errno
import json
import os
from pathlib import Path
import pty
import re
import select
import subprocess
import sys
import tempfile
import termios
import time


def receive(fd, ready, label):
    deadline = time.monotonic() + 5
    output = bytearray()
    while time.monotonic() < deadline:
        if select.select([fd], [], [], 0.1)[0]:
            try:
                data = os.read(fd, 65536)
            except OSError as error:
                if error.errno == errno.EIO:
                    break
                raise
            if not data:
                break
            output.extend(data)
        # Wait for a complete synchronized frame, including the actual pixels.
        if b"\x1b[?2026l" in output and ready(output):
            return
    raise AssertionError(f"{label} failed, final bytes {output[-300:]!r}")


def text(data):
    return re.sub(rb"\x1b\[[0-9;? ]*[a-zA-Z]", b"", data)


def check_mouse(executable):
    with tempfile.TemporaryDirectory() as home:
        look = Path(home, "turbine", "look.json")
        look.parent.mkdir()
        left = {"visible": True, "size": 30, "active": "explorer"}
        look.write_text(json.dumps({"theme": "VS Code OLED", "layout": {"left": left}}))
        env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home, XDG_STATE_HOME=home,
                   XDG_CACHE_HOME=home, XDG_DATA_HOME=home, TERM="xterm-256color",
                   COLORTERM="truecolor", BEN_NO_CRASH_UI="1", TURBINE_GRAPHICS="0")
        master, slave = pty.openpty()
        termios.tcsetwinsize(slave, (30, 100))
        try:
            proc = subprocess.Popen([executable, "--no-automation"], cwd=home,
                                    env=env, stdin=slave, stdout=slave, stderr=slave)
        finally:
            os.close(slave)
        try:
            receive(master, lambda d: b"Explorer" in text(d) and b"\x1b[?1006h" in d,
                    "initial frame and SGR mouse reporting")
            # Require both a visible change and a saved width on mouse-up.
            os.write(master, b"\x1b[<0;30;8M\x1b[<32;40;8M\x1b[<0;40;8m")
            receive(master, lambda d: len(text(d)) > 30 and
                    json.loads(look.read_text())["layout"]["left"]["size"] == 40,
                    "sidebar drag")
            # A fast click is delivered in the same read as pointer motion.
            os.write(master, b"\x1b[<35;6;1M\x1b[<0;6;1M\x1b[<0;6;1m")
            receive(master, lambda d: b"New Text File" in text(d), "File menu")
            os.write(master, b"\x1b")
            receive(master, lambda d: len(text(d)) > 30, "dismiss File menu")
            os.write(master, b"\x1b[<0;6;1M\x1b[<0;6;1m")
            receive(master, lambda d: b"New Text File" in text(d), "reopen File menu")
            os.write(master, b"x")
            assert proc.wait(timeout=5) == 0
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            os.close(master)


if __name__ == "__main__":
    check_mouse(Path(sys.argv[1]).resolve())
    print("PASS terminal File menu and sidebar drag")
