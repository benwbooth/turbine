"""Exercise terminal mouse reporting and incremental redraws on a real PTY.

Run with python3 tests/test_tui_mouse.py /path/to/turbine
"""
from contextlib import contextmanager
import base64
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
            return bytes(output)
    raise AssertionError(f"{label} failed, final bytes {output[-300:]!r}")


def text(data):
    return re.sub(rb"\x1b\[[0-9;? ]*[a-zA-Z]", b"", data)


@contextmanager
def running_tui(executable, *args):
    with tempfile.TemporaryDirectory() as home:
        look = Path(home, "turbine", "look.json")
        look.parent.mkdir()
        left = {"visible": True, "size": 30, "active": "explorer"}
        right = {"visible": False, "size": 24}
        look.write_text(json.dumps({"theme": "VS Code OLED",
                                    "layout": {"left": left, "right": right}}))
        if args:
            Path(home, "demo.txt").write_text("abcdef\n" * 60)
        env = dict(os.environ, HOME=home, XDG_CONFIG_HOME=home, XDG_STATE_HOME=home,
                   XDG_CACHE_HOME=home, XDG_DATA_HOME=home, TERM="xterm-256color",
                   COLORTERM="truecolor", BEN_NO_CRASH_UI="1", TURBINE_GRAPHICS="0",
                   TURBINE_SHELL_INTEGRATION="0")
        master, slave = pty.openpty()
        termios.tcsetwinsize(slave, (40, 118))
        try:
            proc = subprocess.Popen([executable, "--no-automation", *args], cwd=home,
                                    env=env, stdin=slave, stdout=slave, stderr=slave)
        finally:
            os.close(slave)
        try:
            yield master, proc, look
        finally:
            if proc.poll() is None:
                proc.kill()
                proc.wait()
            os.close(master)


def check_mouse(executable):
    with running_tui(executable) as (master, proc, look):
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
        receive(master, lambda d: b"Explorer" in text(d), "dismiss File menu")
        os.write(master, b"\x1b[<0;6;1M\x1b[<0;6;1m")
        receive(master, lambda d: b"New Text File" in text(d), "reopen File menu")
        os.write(master, b"x")
        assert proc.wait(timeout=5) == 0


def click(x, y):
    return f"\x1b[<0;{x};{y}M\x1b[<0;{x};{y}m".encode()


def check_editor(executable):
    with running_tui(executable, "demo.txt") as (master, _, _):
        cursor = re.compile(rb"\x1b\[(\d+);(\d+)H\x1b\[\d q\x1b\[\?25h")
        initial = receive(master, cursor.search, "visible editor cursor")
        row, col = map(int, cursor.search(initial).groups())
        os.write(master, b"\x1b[C")
        moved = f"\x1b[{row};{col+1}H".encode()
        receive(master, lambda d: moved in d and cursor.search(d), "cursor movement")
        os.write(master, b"\x1b[<35;55;10M")
        slider = receive(master, lambda d: "▐".encode() in d, "scrollbar")
        assert not re.search(r"[\U0010ff00-\U0010ff07]", slider.decode())
        os.write(master, b"\x0c")
        receive(master, lambda d: "[T]─[+]─[×]".encode() in text(d), "narrow chat header")
        os.write(master, click(107, 2))
        receive(master, lambda d: b"t" in text(d), "toggle thinking")
        os.write(master, b"\x1b[<35;55;10M" * 200 + click(6, 1))
        menu = receive(master, lambda d: b"New Text File" in text(d), "menu after motion")
        assert b"\x1b[?25h" not in menu.split(b"New Text File")[-1].split(b"\x1b[?2026l")[0]


def check_terminal(executable):
    with running_tui(executable, "demo.txt") as (master, _, _):
        receive(master, lambda d: b"abcdef" in text(d), "open file")
        os.write(master, click(46, 1))
        receive(master, lambda d: b"New Terminal" in text(d), "Terminal menu")
        os.write(master, click(50, 3))
        # Wait for the panel to reach its full height before using cell positions.
        shell_cursor = re.compile(rb"\x1b\[(?:29|30);\d+H\x1b\[\d q\x1b\[\?25h")
        receive(master, lambda d: "[+][▾][×][↑][■]".encode() in text(d)
                and shell_cursor.search(d), "terminal buttons and shell cursor")
        # Clear the shell's display and position the test word at the origin.
        os.write(master, b"printf '\\033[2J\\033[H%s%s\\n' gira ffe\r")
        receive(master, lambda d: b"giraffe" in text(d) and b"\x1b[?25h" in d,
                "embedded shell output and cursor")
        os.write(master, b"\x1b[<0;31;29M\x1b[<32;37;29M\x1b[<0;37;29m")
        copy = b"\x1b]52;c;" + base64.b64encode(b"giraffe") + b"\x07"
        receive(master, lambda d: copy in d and b"giraffe" in text(d), "highlight and copy")
        os.write(master, click(8, 1))
        receive(master, lambda d: b"New Text File" in text(d), "File menu over terminal")


if __name__ == "__main__":
    check_mouse(Path(sys.argv[1]).resolve())
    check_editor(Path(sys.argv[1]).resolve())
    check_terminal(Path(sys.argv[1]).resolve())
    print("PASS terminal selection, menus, sidebar drag, cursor, scrollbar and chat buttons")
