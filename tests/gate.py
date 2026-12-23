"""Run through tests/gate-lab.sh in a new disposable container."""
import json
import os
from pathlib import Path
import shutil
import struct
import subprocess as sp
import tempfile
import threading
import time

assert os.environ["RELAY_DISPOSABLE"] == "yes"
owner = ["runuser", "-u", "relayowner", "--", "relay", "--json"]
client = ["relay", "--json"]
dev = "guest"
workspace = Path("/home/relayowner/work")
temp = tempfile.TemporaryDirectory()
os.environ["RELAY_HOME"] = temp.name


def run(*args, fail=False, admin=False):
    env = os.environ.copy()
    if admin:
        env.pop("RELAY_HOME", None)
    p = sp.run((owner if admin else client) + list(args), env=env,
               capture_output=True, timeout=12)
    assert (p.returncode != 0) == fail, (args, p.stdout, p.stderr)
    return json.loads(p.stdout)


def grant(*extra, duration="until-revoked"):
    return run("grant", "--uid", "19002", "--root", str(workspace),
               "--duration", duration, *extra, admin=True)["id"]


def revoke(key):
    run("revoke", key, admin=True)


def approve(allow):
    for _ in range(50):
        entries = run("approvals", admin=True)["entries"]
        if entries:
            run("approve" if allow else "deny", entries[0]["id"], admin=True)
            return
        time.sleep(.05)
    raise AssertionError("no pending request")


for old in run("grants", admin=True)["entries"]:
    revoke(old["id"])
if workspace.exists():
    shutil.rmtree(workspace)
workspace.mkdir(mode=0o700)
os.chown(workspace, 19001, 19001)
(workspace/"ok").write_text("public")
os.chown(workspace/"ok", 19001, 19001)
secret = workspace.parent / "private"
secret.write_text("not shared")
os.chown(secret, 19001, 19001)
(workspace/"link").symlink_to(secret)
os.link(secret, workspace/"hard")
run("add", dev, "--ssh", "restricted")
run("doctor", dev, fail=True)
key = grant("--approval", "auto")
assert run("cat", dev, "ok")["stdout"] == "public"
for path in ["../private", "/etc/passwd", "link", "hard", "./ok", "x/../../private"]:
    run("cat", dev, path, fail=True)
run("touch", dev, "new", fail=True)
run("exec", dev, "--", "whoami", fail=True)
run("forward", dev, "22", "--local-port", "0", fail=True)
run("session", "create", dev, "--name", "x", fail=True)
for args in [["-tt", "restricted", "touch /tmp/unauthorized"],
             ["-s", "restricted", "sftp"],
             ["-W", "127.0.0.1:2222", "restricted"]]:
    p = sp.run(["ssh", *args], input=b"", capture_output=True, timeout=8)
    assert not Path("/tmp/unauthorized").exists()
    if "-W" in args:
        assert p.returncode and b"prohibited" in p.stderr, p.stderr
    else:
        assert not p.stdout or b"restricted-files" in p.stdout
revoke(key)
key = grant("--access","folder","--approval","risky")
assert run("cat",dev,"ok")["stdout"]=="public"
for allow in [False,True]:
    child = sp.Popen(client + ["touch", dev, "approved"],stdout=sp.PIPE)
    approve(allow)
    assert (child.wait(timeout=5)==0)==allow
    assert (workspace/"approved").exists()==allow
child = sp.Popen(client + ["touch",dev,"pending"],stdout=sp.PIPE)
for _ in range(50):
    if run("approvals",admin=True)["entries"]:
        break
    time.sleep(.05)
revoke(key)
assert child.wait(timeout=5)!=0 and not (workspace/"pending").exists()
key = grant("--approval","auto",duration="day")
policy=Path("/home/relayowner/.config/relay/access/grant-19002")
expired=json.loads(policy.read_text())
expired["expires"]=int(time.time())-1
policy.write_text(json.dumps(expired))
run("cat",dev,"ok",fail=True)
revoke(key)
key = grant("--approval","auto",duration="once")
run("ls",dev,".")
run("ls",dev,".",fail=True)
revoke(key)
key = grant("--access","folder","--approval","auto","--wasm")
src = Path(os.environ["RELAY_HOME"])/"data"
src.write_bytes(b"abc"*100000)
run("push",str(src),"guest:upload")
run("pull","guest:upload",str(src)+".copy")
assert Path(str(src)+".copy").read_bytes()==src.read_bytes()
for name in ["link","hard","../private","/etc/profile"]:
    run("push",str(src),"guest:"+name,"--overwrite",fail=True)
    run("pull","guest:"+name,str(src)+".leak",fail=True)
project=src.parent/"project"
project.mkdir()
(project/"first").write_bytes(b"v1")
run("sync",str(project),"guest:copy")
(project/"first").write_bytes(b"v2")
run("sync",str(project),"guest:copy")
assert run("cat",dev,"copy/first")["stdout"]=="v2"
run("mv",dev,"upload","other")
run("rm",dev,"other")
run("mkdir",dev,"folder")
run("touch",dev,"folder/test")
assert "folder/test" in run("find",dev,"test")["entries"]
wasm = src.with_suffix(".wasm")
wasm.write_bytes(bytes.fromhex("0061736d0100000001060160017f017f030201000707010372756e00000a0601040020000b"))
assert run("sandbox",dev,str(wasm),"--value","9")["value"]==9
# Swap a directory for a symlink concurrently. A read must stay beneath the root.
active = True
def swap():
    while active:
        (workspace/"folder").rename(workspace/"held")
        (workspace/"folder").symlink_to(workspace.parent)
        (workspace/"folder").unlink()
        (workspace/"held").rename(workspace/"folder")
worker = threading.Thread(target=swap)
worker.start()
try:
    for _ in range(8):
        run("cat",dev,"folder/private",fail=True)
finally:
    active=False
    worker.join()
assert secret.read_text()=="not shared"
# Stop an already accepted upload before its commit.
p=sp.Popen(["ssh","-T","restricted","relay bridge --stdio"],stdin=sp.PIPE,stdout=sp.PIPE)
def receive():
    return json.loads(p.stdout.read(struct.unpack(">I",p.stdout.read(4))[0]))
def send(v):
    data=json.dumps(v).encode()
    p.stdin.write(struct.pack(">I",len(data))+data)
    p.stdin.flush()
send(receive()["version"])
header=dict(action=dict(op="push",path="changed",overwrite=False,revision=None), timeout=20,
          manifest=[dict(relative="",dir=False,size=3,hash="ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")])
send(header)
assert receive()["accepted"]
send("eHl6")
assert "Checksum" in receive()["error"]
p.stdin.close()
p.wait(timeout=5)
assert not (workspace/"changed").exists()
p=sp.Popen(["ssh","-T","restricted","relay bridge --stdio"],stdin=sp.PIPE,stdout=sp.PIPE)
send(receive()["version"])
send(dict(action=dict(op="push",path="partial",overwrite=False,revision=None), timeout=20,
          manifest=[dict(relative="",dir=False,size=3,hash="ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")]))
assert receive()["accepted"]
revoke(key)
send("YWJj")
assert receive()["error"]
p.stdin.close()
p.wait(timeout=5)
assert not (workspace/"partial").exists()
print("Forced SSH, identity, isolation, race, approvals, revocation and Wasm passed")
