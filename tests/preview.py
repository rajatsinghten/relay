"""Exercise every MCP tool over stdio with real processes and local IPC."""
import json
import os
from pathlib import Path
import socket
import subprocess
import sys
import tempfile
import time
import urllib.request
from contextlib import ExitStack

RELAY = str(Path(sys.argv[1]).resolve())
PYTHON = sys.executable


class Agent:
    def __init__(self, stack, *args):
        self.child = spawn(stack, "mcp", *args, stdin=subprocess.PIPE, stdout=subprocess.PIPE)
        self.seq = 0
        self.request("initialize", protocolVersion="2025-06-18", capabilities={},
                     clientInfo=dict(name="preview-test", version="1"))
        self.send(dict(method="notifications/initialized"))
        listed = self.request("tools/list")
        self.remaining = {tool["name"] for tool in listed["tools"]}

    def send(self, message):
        self.child.stdin.write((json.dumps(dict(jsonrpc="2.0", **message))+"\n").encode())
        self.child.stdin.flush()

    def request(self, method, **params):
        self.seq += 1
        self.send(dict(id=self.seq, method=method, params=params))
        while True:
            msg = json.loads(self.child.stdout.readline())
            if msg.get("id") == self.seq:
                assert "result" in msg, msg
                return msg["result"]

    def call(self, name, /, fail=False, **args):
        if name != "list_machines":
            args.setdefault("device", "local")
        value = self.request("tools/call", name=name, arguments=args)
        assert bool(value.get("isError")) == fail, (name, value)
        self.remaining.discard(name)
        return value.get("structuredContent", value)

    def close(self):
        self.child.stdin.close()
        assert self.child.wait(timeout=10) == 0


def cleanup(p):
    if p.poll() is None:
        p.kill()
    p.wait(timeout=5)


def spawn(stack, *args, **kwargs):
    p = subprocess.Popen([RELAY, *args], **kwargs)
    stack.callback(cleanup, p)
    return p


def cli(*args):
    return json.loads(subprocess.check_output([RELAY, "--json", *args]))


def receiver(stack, home):
    p = spawn(stack, "serve", "--auto")
    for _ in range(200):
        if (home / "endpoint").exists():
            return p
        time.sleep(.03)
    raise RuntimeError("receiver missing")


def scenario(stack, root):
    os.chdir(root)
    home = root / "state"
    os.environ["RELAY_HOME"] = str(home)
    server = receiver(stack, home)
    profiles = home / "profiles"
    profiles.mkdir()
    (profiles / "read.toml").write_text('workspace = "."\ndevices = ["local"]\ntools = ["stat_file"]')
    filtered = Agent(stack, "--profile", "read")
    assert filtered.remaining == {"stat_file"}
    filtered.call("stat_file", path=".", device="other", fail=True)
    filtered.close()
    a, b = Agent(stack), Agent(stack)
    call = a.call
    assert call("list_machines")["devices"] == ["local"]
    assert "protocol" in call("inspect_machine")
    call("create_directory", path="project")
    path = "project/file"
    call("write_file", path=path, content="before\n")
    call("write_file", path=path, content="oops", fail=True)
    rev = call("stat_file", path=path)["revision"]
    call("apply_patch", path=path, revision=rev, patch="--- a\n+++ b\n@@ -1 +1 @@\n-before\n+after\n")
    assert call("read_file", path=path)["content"] == "after\n"
    call("list_directory", path="project")
    for name, pattern in [("search_files", "file"), ("search_content", "after")]:
        assert call(name, root="project", pattern=pattern)["entries"]
    call("move_file", path=path, to="project/moved")
    call("upload_file", local_path="project/moved", path=path)
    call("download_file", local_path="copy", path=path)
    assert Path("copy").read_bytes() == b"after\n"
    call("download_file", local_path="../outside", path=path, fail=True)
    call("delete_file", path=path)
    assert call("execute_command", argv=[PYTHON, "-c", "print(42)"])["stdout"].strip() == "42"
    assert call("run_script", interpreter="python", source="print(23)")["stdout"].strip() == "23"

    Path("identity.wasm").write_bytes(bytes.fromhex("0061736d0100000001060160017f017f030201000707010372756e00000a0601040020000b"))
    assert call("run_sandbox", local_path="identity.wasm", value=-42)["value"] == -42
    job = call("start_process", argv=[PYTHON, "-u", "-c",
        "import time;print(123);time.sleep(.25);print(456)"])["id"]
    assert call("list_processes")["jobs"]
    text, cursor = "", 0
    for _ in range(20):
        page = call("read_output", id=job, cursor=cursor, wait=True)
        text += page["output"]
        cursor = page["next_cursor"]
        if page["job"]["state"] == "exited":
            break
    assert text.split() == ["123", "456"], text
    assert cli("logs", "local", job, "--cursor", str(cursor))["output"] == ""
    shell = "cmd.exe" if os.name == "nt" else "/bin/sh"
    sid = call("create_session", name="demo", shell=shell)["id"]
    assert call("list_sessions")["jobs"]
    token = call("attach_session", id=sid)["lease"]
    b.call("attach_session", id=sid, fail=True)
    b.call("send_input", id=sid, lease=token, data="x", fail=True)
    expression = "echo %OS%" if os.name == "nt" else "echo $((6*7))"
    marker = os.environ["OS"] if os.name == "nt" else "42"
    call("send_input", id=sid, lease=token, data=expression+"\r")
    text, cursor = "", 0
    for _ in range(30):
        page = call("read_output", id=sid, cursor=cursor, wait=True)
        text += page["output"]
        cursor = page["next_cursor"]
        if marker in text:
            break
    assert marker in text, repr(text)
    call("detach_session", id=sid, lease=token)
    b.call("attach_session", id=sid)
    b.close()
    call("attach_session", id=sid)
    call("stop_session", id=sid)

    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        port = s.getsockname()[1]
    server_job = call("start_process", argv=[PYTHON, "-m", "http.server", str(port),
                                             "--bind", "127.0.0.1"])["id"]
    forward = call("open_forward", port=port)
    url = "http://127.0.0.1:%d/copy" % forward["local_port"]
    for _ in range(30):
        try:
            with urllib.request.urlopen(url, timeout=2) as res:
                assert res.read() == b"after\n"
            break
        except OSError:
            time.sleep(.1)
    else:
        raise RuntimeError("failed to forward")
    call("open_forward", port=port, local_port=forward["local_port"], fail=True)
    call("close_forward", forward_id=forward["forward_id"])
    call("stop_process", id=server_job)
    for job_id in (server_job, sid):
        for _ in range(20):
            status = call("read_output", id=job_id)["job"]["state"]
            if status == "exited":
                break
            time.sleep(.25)
        assert status == "exited", status
    assert not a.remaining, a.remaining
    a.close()
    # The simulated receiver crash leaves the child alive. On Windows its
    # working directory stays locked until the process exits.
    marker = root / "survived"
    job = cli("run", "local", "--background", "--cwd", str(root.parent),
              "--", PYTHON, "-c",
              "import pathlib,sys,time;time.sleep(2);pathlib.Path(sys.argv[1]).touch()",
              str(marker))
    cleanup(server)
    (home / "endpoint").unlink()
    receiver(stack, home)
    assert any(j["id"] == job["id"] and j["state"] == "lost" for j in cli("ps","local")["jobs"])
    for _ in range(200):
        if marker.exists():
            break
        time.sleep(.05)
    assert marker.exists(), "test child did not complete after receiver termination"
    print("All MCP tools, leases, forwarding, restart and profile checks passed")


if __name__ == "__main__":
    start = Path.cwd()
    with tempfile.TemporaryDirectory(dir="/tmp" if sys.platform=="darwin" else None) as tmp:
        try:
            with ExitStack() as stack:
                scenario(stack, Path(tmp))
        finally:
            os.chdir(start)
