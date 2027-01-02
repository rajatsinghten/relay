"""Check keyboard navigation, simplified Serve/Connect screens and terminal restoration."""
from contextlib import ExitStack
from pathlib import Path
import os
import pty
import select
import tempfile
import termios
import time
from preview import spawn
from takeover import read_until


def wait_exit(master, view, timeout=5):
    until = time.monotonic() + timeout
    while view.poll() is None and time.monotonic() < until:
        if select.select([master], [], [], 0.1)[0]:
            try:
                os.read(master, 8192)
            except OSError:
                break
    assert view.wait(timeout=1) == 0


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
    wait_exit(master, view)
    assert termios.tcgetattr(slave) == original
    print("Simplified interactive menu and terminal restoration passed")

    import json
    registry = Path(tmp)/"state"/"devices.json"
    registry.write_text(json.dumps({"alpha": "example", "beta": "other"}))
    view = spawn(stack, stdin=slave, stdout=slave, stderr=slave)
    read_until(master, b"What would you like")
    for keys, expected in [
        (b"j\r", "N Rename"), (b"n", "New alias"), (b"beta\r", "already in use"),
        (b"\r", "N Rename"), (b"n", "New alias"), (b"desk\r", "N Rename"),
        (b"\r", "Passwordless"), (b"\x1b", "N Rename"),
        (b"x", "Delete desk?"), (b"\r", "N Rename"), (b"\x1b", "What would you like"),
    ]:
        os.write(master, keys)
        read_until(master, expected.encode())
    assert json.loads(registry.read_text()) == {"desk": "example", "beta": "other"}
    os.write(master, b"q")
    wait_exit(master, view)
    assert termios.tcgetattr(slave)==original
    print("Border, duplicate protection, rename, cancel and back passed")
