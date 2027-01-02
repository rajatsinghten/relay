"""Independent client and receiver homes over Iroh Anywhere. Never write a developer's client configuration."""
from preview import Agent, ExitStack, Path, RELAY, os, sys, tempfile, subprocess, json
import shutil

with tempfile.TemporaryDirectory(dir=None if os.name=="nt" else "/tmp") as tmp, ExitStack() as stack:
    root=Path(tmp)
    stack.callback(os.chdir, Path.cwd())
    os.chdir(root)
    home=root/"controller"
    os.environ.update(HOME=tmp,CODEX_HOME=str(root/"codex"),RELAY_HOME=str(home))
    server=subprocess.Popen([RELAY,"receive"],stdin=subprocess.PIPE,stderr=subprocess.PIPE,
                            env=dict(os.environ,RELAY_HOME=str(root/"receiver")),text=True,errors="replace")
    stack.callback(server.wait)
    stack.callback(server.kill)
    code=next(s.strip() for s in server.stderr if "R6-" in s)
    def cli(*args,code="",fail=False,extra=None):
        r=subprocess.run([RELAY,"--json",*args],input=code+"\n",text=True,encoding="utf8",errors="replace",
                         capture_output=True,timeout=70,env=dict(os.environ,**(extra or {})))
        assert bool(r.returncode)==fail,(args,r.stdout,r.stderr)
        return json.loads(r.stdout)
    device=cli("pair",code=code)["device"]
    row=cli("devices")["details"][device]
    assert row["hostname"] and row["last_seen"] and row["paired_at"]
    assert cli("devices","--probe")["details"][device]["status"]=="online"
    info=cli("doctor",device)
    assert info["runtimes"]["python"]
    if os.name=="nt":
        assert info["runtimes"]["powershell"] and info["runtimes"]["bash"]
        Path("sample.sh").write_text("echo Git-Bash-ok\n")
        assert cli("run",device,"--bash","sample.sh")["stdout"].strip()=="Git-Bash-ok"
    cfg=root/"codex/config.toml"
    cfg.parent.mkdir(exist_ok=True)
    original='# preserve this\n[mcp_servers.other]\ncommand = "test"\n'
    cfg.write_bytes(original.encode())
    setup=["mcp","setup","--device",device,"--client","codex","--access","coding"]
    assert not cli(*setup)["applied"] and cfg.read_text()==original
    result=cli(*setup,"--apply")
    assert result["verification"].get("inspection"),result
    assert original in cfg.read_text()
    assert not cli(*setup,"--apply")["changed"]
    edited=cfg.read_text()
    cfg.write_bytes((edited+"# concurrent edit\n").encode())
    cli("mcp","undo","--client","codex",fail=True)
    assert "concurrent edit" in cfg.read_text()
    cfg.write_bytes(edited.encode())
    assert cli("mcp","status")["clients"]["codex"]["relay"]["profile"]=="agent-codex"
    a=Agent(stack,"--profile","agent-codex")
    assert a.call("list_machines")["devices"]==[device]
    assert a.call("execute_command",device=device,argv=[sys.executable,"-c","print(42)"])["stdout"].strip()=="42"
    a.call("execute_command",device=device,argv=["hostname"],visible=True,fail=True)
    script=Path("example.py")
    script.write_text("print('executed')")
    assert cli("run",device,"--script",str(script),"--upload","--lang","python")["stdout"].strip()=="executed"
    assert "visible" in cli("run",device,"--python",str(script),"--visible",fail=True)["error"].lower()
    a.call("run_script",device=device,source="print(42)",interpreter="python",visible=True,fail=True)
    assert "missing-relay-program" in cli("exec",device,"--","missing-relay-program",fail=True)["error"]
    bad=root/"not-dir"
    bad.write_text("x")
    assert "not-dir" in cli("devices",extra={"RELAY_HOME":str(bad)},fail=True)["error"]
    if os.name=="nt" or shutil.which("pwsh"):
        source='''$n = 500
foreach ($i in 1..$n) {
  Write-Output $i
}
Write-Output "done $($args[0])"
'''
        ps=Path("loop test.ps1")
        ps.write_text(source)
        expected=[str(i) for i in range(1,501)]+["done a $b café"]
        for mode in ["stdin","upload"]:
            args=["--upload"] if mode=="upload" else []
            result=cli("run",device,"--powershell",str(ps),*args,"--","a $b café")
            assert result["stdout"].splitlines()==expected,result
            assert a.call("run_script",device=device,interpreter="powershell",source=source,mode=mode,args=["a $b café"])["stdout"].splitlines()==expected
        for body,status in [("throw 'failed'",1),("if (",1),("exit 7",7),("cmd /c exit 9" if os.name=="nt" else "sh -c 'exit 9'",9)]:
            ps.write_text(body)
            assert cli("run",device,"--powershell",str(ps),fail=True)["exit_code"]==status
            assert a.call("run_script",device=device,interpreter="powershell",source=body)["exit_code"]==status
        ps.write_text("Start-Sleep 5")
        assert cli("run",device,"--powershell",str(ps),"--timeout","1",fail=True)["timed_out"]
    registry=home/"devices.json"
    initial=registry.read_bytes()
    registry.write_text(json.dumps({device:"paired://iroh-0000000000000000000000000000000000000000000000000000000000000000/00000000-0000-4000-8000-000000000001"}))
    assert "Pairing changed" in cli("mcp","status")["profiles"]["agent-codex"]["issue"]
    a.call("inspect_machine",device=device,fail=True)
    registry.write_text("{}")
    a.call("list_machines",fail=True)
    assert device in cli("mcp","status")["profiles"]["agent-codex"]["issue"]
    registry.write_bytes(initial)
    cli(*setup[:-1],"inspect","--apply",fail=True)
    cli(*setup[:-1],"inspect","--apply","--replace")
    a.call("list_machines",fail=True)
    a.close()
    cli("mcp","undo","--client","codex")
    assert cli("mcp","check","--profile","agent-codex","--device",device)["inspection"]
    if os.name!="nt":
        for client in ["claude","antigravity","antigravity-legacy","antigravity-ide","antigravity-ide-legacy","cursor","commandcode","generic"]:
            r=cli(*setup[:5],client,"--apply")
            assert r["verification"]["inspection"]
            if client!="generic":
                path=Path(r["client_path"])
                assert root in path.parents
                assert json.loads(path.read_text())["mcpServers"]["relay"]["args"][-1]=="agent-"+client
                if client in ("antigravity","antigravity-ide"):
                    assert path == root/".gemini/config/mcp_config.json"
                    assert r["verification"]["discovery_fallback_checked"]
                    tools=r["mcpServers"]["relay"]["tools"]
                    assert set(tools)=={"list_machines","inspect_machine"}
                    assert all(t["eager"] for t in tools.values())
            cli("mcp","undo","--client",client)
        # A migrated legacy path can be a symlink to the current global config.
        global_cfg = root/".gemini/config/mcp_config.json"
        legacy_cfg = root/".gemini/antigravity/mcp_config.json"
        global_cfg.write_text(json.dumps({"mcpServers":{"relay":{
            "disabled":True, "disabledTools":["execute_command"],
            "tools":{"inspect_machine":{"eager":False}}
        }}}))
        legacy_cfg.symlink_to(global_cfg)
        plan=cli(*setup[:5],"antigravity","--access","coding")
        assert plan["requires_replace"]
        spec=plan["mcpServers"]["relay"]
        assert spec["disabled"] and spec["disabledTools"]==["execute_command"]
        assert not spec["tools"]["inspect_machine"]["eager"]
        assert spec["tools"]["run_script"]["eager"]
        status=cli("mcp","status")["clients"]
        assert status["antigravity-legacy"]["shared_with"]=="antigravity"
        assert not status["antigravity"]["relay"]["enabled"]
    print("PASS discovery, config preview, binding, commands, missing/stale profile, rollback and runtime checks")
