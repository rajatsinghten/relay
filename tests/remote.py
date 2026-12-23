"""Opt-in SSH test. Pass RELAY_BINARY PROFILE DEVICE for a disposable POSIX receiver."""
import sys
import subprocess
import urllib.request
import uuid
from contextlib import ExitStack
from preview import Agent, cli

_, relay, profile, device = sys.argv
assert device != "local"
directory = "relay-preview-" + uuid.uuid4().hex
code = """
from http.server import HTTPServer, SimpleHTTPRequestHandler
server = HTTPServer(('127.0.0.1', 0), SimpleHTTPRequestHandler)
print(server.server_port, flush=True)
server.serve_forever()
"""
with ExitStack() as stack:
    agent = Agent(stack, "--profile", profile)

    def call(tool, **kwargs):
        return agent.call(tool, device=device, **kwargs)

    call("create_directory", path=directory)
    path = directory + "/index.html"
    job = None
    try:
        call("write_file", path=path, content="bad\n")
        rev = call("read_file", path=path)["revision"]
        call("apply_patch", path=path, patch="--- a\n+++ b\n@@ -1 +1 @@\n-bad\n+preview\n", revision=rev)
        job = call("start_process", cwd=directory, argv=["python3", "-u", "-c", code])["id"]
        agent.close()
        agent = Agent(stack, "--profile", profile)
        for _ in range(10):
            page = call("read_output", id=job, cursor=0, wait=True)
            if page["output"].strip():
                break
        forward = call("open_forward", port=int(page["output"].strip()))
        with urllib.request.urlopen("http://127.0.0.1:%d/" % forward["local_port"], timeout=10) as res:
            assert res.read() == b"preview\n"
        call("close_forward", forward_id=forward["forward_id"])
    finally:
        if job:
            cli("stop", device, job)
        cli("rm", device, directory, "--recursive")
    agent.close()
    job = cli("run", device, "--background", "--", "sh", "-c", "echo first; sleep 1; echo second")
    lines = subprocess.check_output([relay, "logs", device, job["id"], "--follow"], timeout=15)
    assert lines.splitlines() == [b"first", b"second"]
    print("Remote edit, start, reconnect, read, forward and follow passed")
