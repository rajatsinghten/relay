"""Opt-in internet smoke test with independent, disposable receiver and controller."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
from contextlib import ExitStack
from preview import Agent

exe=str(Path(sys.argv[1]).resolve())
with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
    stack.callback(os.chdir, Path.cwd())
    os.chdir(tmp)
    home=Path(tmp)/"controller"
    os.environ["RELAY_HOME"]=str(home)
    def start():
        p=subprocess.Popen([exe,"receive","--anywhere"],env=dict(os.environ,RELAY_HOME=str(Path(tmp)/"server")),
                           stdin=subprocess.PIPE,stderr=subprocess.PIPE,text=True)
        stack.callback(p.wait)
        stack.callback(p.kill)
        return p
    def until(token):
        for line in server.stderr:
            if token in line:return line.strip()
            if "relay:" in line: raise RuntimeError(line)
        raise RuntimeError(server.poll())
    def cli(*args,code="",fail=False):
        r=subprocess.run([exe,"--json",*args],input=code+"\n",text=True,capture_output=True,timeout=70)
        assert bool(r.returncode)==fail,(args,r.stderr)
        if not fail:return json.loads(r.stdout)
    server=start()
    code=until("R6-")
    print("Online",flush=True)
    assert len(code)==68
    dev=cli("pair",code=code)["device"]
    print("Paired",flush=True)
    cli("pair",code=code,fail=True)
    assert code not in (home/"devices.json").read_text()
    server.terminate()
    server.wait()
    server=start()
    until("trusted device")
    profiles=home/"profiles"
    profiles.mkdir(exist_ok=True)
    (profiles/"test.toml").write_text('workspace = "."\ndevices = ["'+dev+'"]\n')
    a=Agent(stack,"--profile","test")
    assert a.call("execute_command",device=dev,argv=[sys.executable,"-c","print(6*7)"])["stdout"].strip()=="42"
    a.close()
    server.stdin.write("r\n")
    server.stdin.flush()
    assert server.wait(timeout=10)==0
    assert not list((Path(tmp)/"server").glob("*trusted-*.key"))
    print("PASS Anywhere enrollment, replay rejection, restart, MCP command, revocation")
