"""Run attached to a real Unix terminal pair and exercise human override."""
import os
import select
import subprocess
import tempfile
import time
from contextlib import ExitStack
from pathlib import Path
from preview import Agent, cli, receiver, spawn

def read_until(master, target):
    buf = b""
    until = time.monotonic() + 8
    while time.monotonic() < until:
        if select.select([master], [], [], .2)[0]:
            buf += os.read(master, 8192)
            if target in buf:
                return
    raise RuntimeError(repr(buf))

def exercise(stack, tmux=False):
    import pty, termios
    agent = Agent(stack)
    master, slave = pty.openpty()
    termios.tcsetwinsize(slave,(30,100))
    stack.callback(os.close, master)
    stack.callback(os.close, slave)
    if tmux:
        cli("tmux","create","local","--name","human")
        args = ["attach","local:human"]
    else:
        args = ["share","--name","human","--shell","/bin/sh"]
    viewer = spawn(stack, *args,
                   stdin=slave, stdout=slave, stderr=slave)
    read_until(master, b"Ctrl+G")
    claim = agent.call("attach_session", id="human")
    token = claim["lease"]
    agent.call("send_input", id="human", lease=token, data="echo $((22+23))\r")
    read_until(master, b"45")
    os.write(master, b"echo $((30+21))\r")
    read_until(master, b"51")
    agent.call("send_input", id="human", lease=token, data="echo stale\r", fail=True)
    assert cli("sessions", "local")["jobs"][0]["paused"]
    os.write(master, b"\x07")
    for _ in range(40):
        if not cli("sessions", "local")["jobs"][0]["paused"]:
            break
        time.sleep(.05)
    agent.call("attach_session", id="human")
    os.write(master, b"\x1d")
    assert viewer.wait(timeout=5) == 0
    assert cli("sessions", "local")["jobs"][0]["state"] == "running"
    agent.call("stop_session", id="human")
    for _ in range(80):
        if cli("sessions","local")["jobs"][0]["state"] == "exited":
            break
        time.sleep(.05)
    else:
        raise AssertionError("terminal did not stop")
    agent.close()
    print("Live viewer, takeover, pause, resume and detach passed")

if __name__ == "__main__":
    with tempfile.TemporaryDirectory(dir="/tmp") as tmp, ExitStack() as stack:
        home = Path(tmp) / "state"
        os.environ["RELAY_HOME"] = str(home)
        receiver(stack, home)
        exercise(stack)
