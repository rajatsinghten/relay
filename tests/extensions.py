"""Cross-platform dry runs, conflict handling, exclusions, watches and discovery."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time
from contextlib import ExitStack
from preview import cli, receiver, spawn, RELAY

def fails(*args):
    p=subprocess.run([RELAY,*args],capture_output=True,timeout=15)
    assert p.returncode, args
    return p.stderr

def exercise(root,stack):
    home=root/"private"
    os.environ["RELAY_HOME"]=str(home)
    receiver(stack,home)
    src=root/"source"
    dst=root/"destination"
    src.mkdir()
    (src/"nested").mkdir()
    local=src/"nested"/"note"
    remote=dst/"nested"/"note"
    local.write_text("one")
    for name in [".git","node_modules",".aws",".ssh"]:
        (src/name).mkdir()
        (src/name/"ignore").touch()
    for name in [".env.local","token.pem","credentials.json","id_rsa"]:
        (src/name).touch()
    args=["sync",str(src),"local:"+str(dst)]
    assert cli(*args,"--dry-run")["dry_run"] and not dst.exists()
    cli(*args)
    assert remote.read_text()=="one" and len(list(dst.rglob("*")))==2
    local.write_text("two")
    cli(*args)
    assert remote.read_text()=="two"
    remote.write_text("other")
    local.write_text("three")
    assert b"CONFLICT" in fails(*args) and remote.read_text()=="other"
    remote.write_text("two")
    p=spawn(stack,*args,"--watch",stdout=subprocess.PIPE)
    assert p.stdout.readline()
    local.write_text("four")
    for _ in range(100):
        if remote.read_text()=="four":
            break
        time.sleep(.1)
    assert remote.read_text()=="four"
    p.terminate()
    p.wait(10)
    local.unlink()
    cli(*args)
    assert remote.exists()
    (home/"catalog.json").write_text('{"vm":"user@vm.example"}')
    assert cli("discover","local")["inventory"]=={"vm":"user@vm.example"}
    assert "vm" not in cli("devices")["profiles"]
    cli("add","vm","--ssh","example.invalid")
    cli("route","vm","--fallback","jump")
    assert cli("route","vm")["route"]==["example.invalid","jump"]
    cli("route","vm","--clear")
    assert cli("route","vm")["route"] is None
    bad=root/"bad.wasm"
    bad.write_bytes(b"bad")
    fails("sandbox","local",str(bad))
    if sys.platform!="linux":
        fails("gate")
        fails("grant","--uid","100","--root",str(src))
        fails("tmux","create","local","--name","tm")
    print("Extension checks passed")

if __name__=="__main__":
    with tempfile.TemporaryDirectory(dir="/tmp" if sys.platform=="darwin" else None) as tmp, ExitStack() as stack:
        exercise(Path(tmp),stack)
