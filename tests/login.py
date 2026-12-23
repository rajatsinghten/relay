"""Validate login configuration in an isolated home with stub OS commands."""
import json
import os
from pathlib import Path
import plistlib
import subprocess
import sys
import tempfile

binary = Path(sys.argv[1]).resolve()
mac = sys.platform == "darwin"
assert mac or sys.platform == "linux"
with tempfile.TemporaryDirectory(dir="/tmp") as root:
    base = Path(root)
    command = base / ("launchctl" if mac else "systemctl")
    command.write_text('#!/bin/sh\necho "$*" >> "$HOME/invocations"\n')
    command.chmod(0o700)
    env = {"HOME": root, "XDG_CONFIG_HOME": root, "PATH": root}
    def service(*args):
        return json.loads(subprocess.check_output([binary, "service", *args], env=env))
    assert not service("status")["installed"]
    assert service("install", "--on-login", "--auto")["installed"]
    if mac:
        spec = base / "Library/LaunchAgents/dev.relay.receiver.plist"
        data = plistlib.loads(spec.read_bytes())
        assert data["RunAtLoad"] and data["ProgramArguments"] == [str(binary), "serve", "--auto"]
    else:
        spec = base / "systemd/user/relay-receiver.service"
        assert 'ExecStart="' + str(binary) + '" serve --auto' in spec.read_text()
    assert not service("uninstall")["installed"]
    assert not spec.exists()
    assert len((base / "invocations").read_text().splitlines()) >= 2
    print("Isolated login configuration passed")
