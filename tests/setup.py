"""Exercise native installation, setup choices and Linux provisioning without elevation."""
import os
from pathlib import Path
import pty
import select
import subprocess
import sys
import tempfile
import termios
from takeover import read_until

package = Path(sys.argv[1]).resolve()
with tempfile.TemporaryDirectory(dir="/tmp") as tmp:
    root = Path(tmp)
    env = dict(os.environ, HOME=tmp, RELAY_HOME=str(root / "state"))
    relay = root / ".local/bin/relay"
    for _ in range(2):
        subprocess.run(["sh", package / "install.sh"], env=env, stdin=subprocess.DEVNULL, check=True)
        assert relay.read_bytes() == (package / "relay").read_bytes()
    assert not list(relay.parent.glob("relay.backup.*"))
    master, slave = pty.openpty()
    termios.tcsetwinsize(slave, (24, 85))
    original = termios.tcgetattr(slave)
    for key in [b"jj\r", b"\r"]:
        termios.tcflush(slave, termios.TCIOFLUSH)
        while select.select([master], [], [], 0)[0]:
            os.read(master, 8192)
        with subprocess.Popen([relay, "setup"], env=env, stdin=slave, stdout=slave, stderr=slave) as child:
            try:
                read_until(master, b"Serve and connect")
                os.write(master, key)
                if key == b"\r":
                    read_until(master, b"OpenSSH is ready")
                assert child.wait(timeout=5) == 0
                assert termios.tcgetattr(slave) == original
            finally:
                if child.poll() is None:
                    child.kill()
    os.close(master)
    os.close(slave)

    # Substitute only the isolated test copy's fixed system paths.
    script = Path("deploy/openssh-linux.sh").read_text().replace(
        "PATH=/usr/sbin:/usr/bin:/sbin:/bin", "PATH=" + tmp
    ).replace("/run/systemd/system", tmp)
    def stub(name, body):
        path = root / name
        path.write_text('#!/bin/sh\necho "' + name + ' $*" >> "$HOME/log"\n' + body + "\n")
        path.chmod(0o700)

    stub("systemctl", """case "$1" in
        show) echo loaded ;;
        is-active) [ "$3" = ssh.service ] ;;
        start) exit 0 ;;
    esac""")
    stub("ssh", "exit 0")
    stub("sshd", "exit 0")
    def simulate(role):
        (root / "log").write_text("")
        subprocess.run(["/bin/sh", "-c", script, "setup", role], env=env, check=True)
        return (root / "log").read_text()

    assert simulate("client") == "ssh -V\n"
    assert "systemctl start ssh.service" in simulate("server")
    for manager in ("apt-get", "dnf", "pacman", "zypper"):
        (root / "sshd").unlink()
        stub(manager, 'if [ "$1" != update ]; then /bin/cp "$HOME/ssh" "$HOME/sshd"; fi')
        output = simulate("server")
        assert manager in output and "openssh" in output and "systemctl start ssh.service" in output
        (root / manager).unlink()
    print("Native install, repeat install, skip, client checks and simulated Linux setup passed")
