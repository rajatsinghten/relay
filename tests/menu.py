"""Check keyboard navigation, simplified Serve/Connect screens and terminal restoration."""
from contextlib import ExitStack
from pathlib import Path
import os
import pty
import tempfile
import termios
from preview import spawn
from takeover import read_until

with tempfile.TemporaryDirectory(dir="/tmp") as tmp, ExitStack() as stack:
    os.environ["RELAY_HOME"] = str(Path(tmp) / "state")
    master, slave = pty.openpty()
    stack.callback(os.close, master)
    stack.callback(os.close, slave)
    termios.tcsetwinsize(slave, (24, 85))
    original = termios.tcgetattr(slave)

    view = spawn(stack, stdin=slave, stdout=slave, stderr=slave)
    read_until(master, b"What would you like")
    # Serve -> Access level -> Esc back -> Connect -> Pair new PC -> Esc back -> Quit
    os.write(master, b"\r")
    read_until(master, b"Access level")
    os.write(master, b"\x1b")
    read_until(master, b"What would you like")
    os.write(master, b"j\r")
    read_until(master, b"Pair new PC")
    os.write(master, b"\x1b")
    read_until(master, b"What would you like")
    os.write(master, b"q")
    assert view.wait(timeout=5) == 0
    assert termios.tcgetattr(slave) == original
    print("Simplified interactive menu and terminal restoration passed")
