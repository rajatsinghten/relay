"""Check navigation, detailed view, refresh and terminal restoration."""
import os
from pathlib import Path
import pty
import tempfile
import termios
from contextlib import ExitStack
from preview import receiver,spawn
from takeover import read_until

with tempfile.TemporaryDirectory(dir="/tmp") as tmp, ExitStack() as stack:
    home=Path(tmp)/"state"
    os.environ["RELAY_HOME"]=str(home)
    receiver(stack,home)
    master,slave=pty.openpty()
    stack.callback(os.close,master)
    stack.callback(os.close,slave)
    termios.tcsetwinsize(slave,(28,100))
    original=termios.tcgetattr(slave)
    view=spawn(stack,"dashboard",stdin=slave,stdout=slave,stderr=slave)
    read_until(master,b"Local receiver")
    for key,expected in [(b"\t",b"Jobs"),(b"\t",b"Terminals"),(b"d",b"jobs"),(b"r",b"jobs")]:
        os.write(master,key)
        read_until(master,expected)
    os.write(master,b"q")
    assert view.wait(timeout=5)==0
    assert termios.tcgetattr(slave)==original
    print("Dashboard navigation and terminal restoration passed")

    # Synthetic public endpoint and disposable credential. No network requests.
    import json
    import uuid
    key_id = uuid.uuid4()
    route = f"paired://iroh-{'58' + '66' * 31}/{key_id}"
    registry = home / "devices.json"
    registry.write_text(json.dumps({"admin-old": route, "work": "example"}))
    key_path = home / f"controller-{key_id}.key"
    key_path.write_bytes(bytes(32))
    view = spawn(stack, "dashboard", stdin=slave, stdout=slave, stderr=slave)

    def press(key, expected):
        os.write(master, key)
        read_until(master, expected)

    read_until(master, b"Local receiver")
    press(b"j", b"N Rename")
    press(b"n", b"New alias")
    press(b"desk\r", b"admin-desk")
    assert json.loads(registry.read_text())["admin-desk"] == route
    assert key_path.exists()
    press(b"x", b"Delete admin-desk?")
    press(b"\x1b", b"N Rename")
    assert key_path.exists()
    press(b"\x1b[3~", b"Delete admin-desk?")
    press(b"j\r", b"Saved devices")
    assert not key_path.exists()
    assert json.loads(registry.read_text()) == {"work": "example"}
    os.write(master,b"q")
    assert view.wait(timeout=5)==0
    assert termios.tcgetattr(slave)==original
    print("Dashboard rename, cancellation, Delete and credential cleanup passed")
