"""Exercise CLI paths not covered by the MCP and receiver smoke tests on Unix."""
import json, os, pty, subprocess, tempfile, termios, time
from contextlib import ExitStack
from pathlib import Path
from preview import RELAY, cli, receiver, spawn
from takeover import read_until

with tempfile.TemporaryDirectory(dir="/tmp") as tmp, ExitStack() as stack:
    root = Path(tmp)
    stack.callback(os.chdir, Path.cwd())
    os.chdir(root)
    home = root / "relay"
    os.environ.update(RELAY_HOME=str(home), HOME=tmp, SHELL="/bin/sh")
    receiver(stack, home)
    for action in ["connect", "inspect", "doctor"]:
        assert cli(action, "local")["hostname"]
    assert cli("exec", "local", "--shell", "echo hello")["stdout"].strip() == "hello"
    editor = root / "editor"
    editor.write_text('#!/bin/sh\nprintf edited > "$1"\n')
    editor.chmod(0o700)
    os.environ["EDITOR"] = str(editor)
    cli("touch","local","test")
    cli("edit","local","test")
    assert (root / "test").read_text() == "edited"
    assert len(cli("ls","local")["entries"]) >= 2
    job = cli("run","local","--background","--","sh","-c","echo hello; sleep 15")
    assert job["id"] in [j["id"] for j in cli("ps","local")["jobs"]]
    for i in range(40):
        if b"hello" in subprocess.check_output([RELAY,"logs","local",job["id"]]):
            break
        time.sleep(.05)
    else:
        raise AssertionError("No job output")
    cli("stop","local",job["id"])
    cli("session","create","local","--name","demo","--shell","/bin/sh")
    cli("session","send","local","demo","--line","echo marker")
    master, slave = pty.openpty()
    stack.callback(os.close, master)
    stack.callback(os.close, slave)
    termios.tcsetwinsize(slave,(30,100))
    original=termios.tcgetattr(slave)
    for key in (b"\x1b[21~", b"\x1d"):
        view = spawn(stack,"attach","local:demo",stdin=slave,stdout=slave,stderr=slave)
        read_until(master,b"Ctrl+G")
        os.write(master,key)
        assert view.wait(timeout=6)==0
        assert termios.tcgetattr(slave)==original
        assert cli("sessions","local")["jobs"][0]["state"]=="running"
    cli("session","resume","local","demo")
    cli("session","stop","local","demo")
    (home/"devices.json").write_text(json.dumps({"example":"dummy"}))
    assert cli("rename","example","desk")["device"]=="desk"
    assert "desk" in cli("devices")["details"]
    cli("remove","desk")
    print("PASS CLI, editor, jobs, shell reattachment via F10 and Ctrl+], device edits")
