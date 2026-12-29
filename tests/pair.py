"""Exercise two independent installations over loopback with no SSH or shared state."""
import os, re, subprocess, sys, tempfile
from pathlib import Path

exe = str(Path(sys.argv[1]).resolve())
ip = "127.0.0.1"
with tempfile.TemporaryDirectory(dir=None if os.name=="nt" else "/tmp") as tmp:
    root=Path(tmp)
    def env(name):
        return dict(os.environ, RELAY_HOME=str(root/name))
    def cli(*args, code="", fail=False, user="mac"):
        r=subprocess.run([exe,*args],cwd=root,input=code+"\n",capture_output=True,
                         env=env(user),text=True,timeout=20)
        assert (r.returncode!=0)==fail,(args,r.stdout,r.stderr)
        return r.stdout+r.stderr
    def start():
        return subprocess.Popen([exe,"receive","--loopback"],cwd=root,env=env("pc"),
            stderr=subprocess.PIPE,stdin=subprocess.PIPE,text=True,encoding="utf-8",errors="replace")
    def waitfor(token):
        for line in server.stderr:
            if token in line:return line
        raise AssertionError(server.poll())
    server=start()
    try:
        code="".join(re.findall(r"\d",waitfor("Relay code")))
        assert len(code)==10
        assert "already running" in cli("receive","--loopback",user="pc")
        wrong=str((int(code)+1)%10**10).zfill(10)
        cli("pair",ip,code=wrong,fail=True)
        if os.name != "nt":
            import pty, termios
            from takeover import read_until
            def menu(user, actions):
                master,slave=pty.openpty()
                termios.tcsetwinsize(slave,(26,100))
                child=subprocess.Popen([exe],cwd=root,env=env(user),stdin=slave,stdout=slave,stderr=slave)
                try:
                    for expected,keys in actions:
                        read_until(master,expected)
                        os.write(master,keys)
                    assert child.wait(timeout=10)==0
                finally:
                    if child.poll() is None:child.kill(); child.wait()
                    os.close(master)
                    os.close(slave)
            menu("pc",[(b"Receiver status",b"q")])
            server.stdin.write("p\n")
            server.stdin.flush()
            another="".join(re.findall(r"\d",waitfor("Relay code")))
            if another!=code:
                cli("pair",ip,code=code,fail=True)
            code=another
            menu("ui",[(b"What would you like",b"j\r"),(b"Pair new PC",b"\r"),
                (b"IP address",b"127.0.0.1\r"),(b"Relay code",code.encode()+b"\r"),
                (b"Passwordless",b"\r"),(b"Ctrl+G",b"echo $((491+71))\r"),(b"562",b"exit\r")])
            server.stdin.write("p\n")
            server.stdin.flush()
            code="".join(re.findall(r"\d",waitfor("Relay code")))
        result=cli("pair",ip,code=code)
        assert "connected" in result
        cli("pair",ip,code=code,user="other",fail=True)
        device="pc-127-0-0-1"
        for i in range(2):
            assert "success-"+str(i) in cli("exec",device,"--",sys.executable,"-c",f"print('success-{i}')")
        (root/"original").write_bytes(os.urandom(301000))
        cli("push","original",device+":remote-copy")
        cli("pull",device+":remote-copy","returned")
        assert (root/"original").read_bytes()==(root/"returned").read_bytes()
        server.terminate()
        server.wait(timeout=10)
        server=start()
        waitfor("trusted device")
        assert "resumed" in cli("exec",device,"--",sys.executable,"-c","print('resumed')")
        server.stdin.write("r\n")
        server.stdin.flush()
        assert server.wait(timeout=10)==0
        server=start()
        waitfor("Relay code")
        cli("connect",device,fail=True)
        cli("remove",device)
        assert not list((root/"mac").glob("controller-*.key"))
        print("PASS wrong code, pairing, duplicate start, single use, two commands, binary transfer, restart, revocation")
    finally:
        if server.poll() is None:
            server.kill()
            server.wait()
