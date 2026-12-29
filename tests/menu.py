"""Check keyboard navigation, explicit auto opt-in and terminal cleanup."""
from contextlib import ExitStack
from pathlib import Path
import os
import pty
import select
import tempfile
import termios
from preview import spawn, cli, RELAY
from takeover import read_until

with tempfile.TemporaryDirectory(dir="/tmp") as tmp, ExitStack() as stack:
    os.environ["RELAY_HOME"] = str(Path(tmp) / "state")
    master, slave = pty.openpty()
    stack.callback(os.close, master)
    stack.callback(os.close, slave)
    termios.tcsetwinsize(slave, (24, 85))
    original = termios.tcgetattr(slave)
    for serve in (False, True):
        view = spawn(stack, stdin=slave, stdout=slave, stderr=slave)
        read_until(master, b"What would you like")
        os.write(master, b"jjjj\r")
        read_until(master, b"Auto until stopped")
        os.write(master, b"\x1b[B\r")
        read_until(master, b"Start auto mode")
        if serve:
            os.write(master, b"\x1b[B\r")
            # A host with no active sshd offers setup or continuing locally.
            output = b""
            while b"Auto approval: true" not in output:
                assert select.select([master], [], [], 8)[0], output
                output += os.read(master, 8192)
                if b"Local only" in output:
                    os.write(master, b"\r")
                    output = b""
            assert cli("inspect", "local")["hostname"]
        else:
            os.write(master, b"\r")
            read_until(master, b"What would you like")
            os.write(master, b"\x1b[B\r")
            read_until(master, b"Add device")
            os.write(master, b"\x1b")
            read_until(master, b"What would you like")
            os.write(master, b"q")
            assert view.wait(timeout=5) == 0
        assert termios.tcgetattr(slave) == original
    print("Interactive menu and automatic receiver passed")

    # Loop the SSH command back to the real local bridge and receiver.
    ssh = Path(tmp) / "ssh"
    ssh.write_text('#!/bin/sh\n[ "$1" = -V ] && exit 0\nexec "$TEST_RELAY" bridge --stdio\n')
    ssh.chmod(0o700)
    os.environ.update(TEST_RELAY=RELAY, PATH=tmp + ":" + os.environ["PATH"])
    cli("add", "fixture", "--ssh", "example")
    for resume in (False, True):
        view = spawn(stack, stdin=slave, stdout=slave, stderr=slave)
        read_until(master, b"What would you like")
        os.write(master, b"j\r")
        read_until(master, b"Add device")
        os.write(master, b"j\r")
        read_until(master, b"Resume shell")
        if resume:
            os.write(master, b"j\r")
            read_until(master, b"live-")
        os.write(master, b"\r")
        read_until(master, b"Ctrl+G")
        if resume:
            os.write(master, b"echo $((RELAY_MENU_TEST + 2))\r")
            read_until(master, b"941")
            os.write(master, b"exit\r")
        else:
            os.write(master, b"RELAY_MENU_TEST=939; echo $((12+22))\r")
            read_until(master, b"34")
            os.write(master, b"\x1d")
        status = view.wait(timeout=8)
        if status:
            remaining = b""
            while select.select([master], [], [], 0)[0]:
                remaining += os.read(master, 8192)
            raise AssertionError((resume, status, remaining[-1500:]))
        assert termios.tcgetattr(slave) == original
    print("Opening, detaching and resuming a shell passed")
