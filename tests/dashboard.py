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
    for key,expected in [(b"\t",b"Jobs"),(b"\t",b"Terminals"),(b"\t",b"Local grants"),
                         (b"\t",b"Local approvals"),(b"d",b"entries"),(b"r",b"entries")]:
        os.write(master,key)
        read_until(master,expected)
    os.write(master,b"q")
    assert view.wait(timeout=5)==0
    assert termios.tcgetattr(slave)==original
    print("Dashboard navigation and terminal restoration passed")
