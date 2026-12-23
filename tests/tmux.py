"""Linux tmux adapter tests on private sockets."""
import os
from contextlib import ExitStack
import subprocess
import tempfile
from pathlib import Path
from preview import cli, receiver
from takeover import exercise

with tempfile.TemporaryDirectory() as tmp, ExitStack() as stack:
    home = Path(tmp)/"state"
    os.environ.update(RELAY_HOME=str(home), TMUX_TMPDIR=tmp, SHELL="/bin/sh")
    os.environ.pop("TMUX",None)
    receiver(stack,home)
    subprocess.run(["tmux","new-session","-d","-s","existing","echo existing-pane; sleep 60"],check=True)
    stack.callback(subprocess.run,["tmux","kill-server"])
    text=cli("tmux","list","local")["text"]
    assert "existing" in text
    pane=cli("tmux","capture","local",text.split()[0])
    assert pane["read_only"] and "existing-pane" in pane["text"]
    exercise(stack,tmux=True)
