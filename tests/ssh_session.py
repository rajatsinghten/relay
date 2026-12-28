"""Optional Unix integration test. Requires asyncssh and the OpenSSH client."""
import asyncio
import json
import os
from pathlib import Path
import sys
import tempfile

import asyncssh

relay = str(Path(sys.argv[1]).resolve())


async def test(root):
    connections = []
    commands = []
    user = asyncssh.generate_private_key("ssh-ed25519")
    key = asyncssh.generate_private_key("ssh-ed25519")
    user.write_private_key(root / "key")

    class Server(asyncssh.SSHServer):
        def connection_made(self, conn):
            connections.append(conn)

        def public_key_auth_supported(self):
            return True

        def validate_public_key(self, name, public):
            return public == user.convert_to_public()

    async def serve(proc):
        commands.append(proc.command)

        def send(obj):
            data = json.dumps(obj).encode()
            proc.stdout.write(len(data).to_bytes(4, "big") + data)

        async def receive():
            n = int.from_bytes(await proc.stdin.readexactly(4), "big")
            return json.loads(await proc.stdin.readexactly(n))

        send({"version": 2})
        assert await receive() == 2
        await receive()
        send({"accepted": True})
        send({"result": {"hostname": "fixture"}})
        proc.exit(0)

    async with await asyncssh.listen(
        "127.0.0.1", 0, server_factory=Server, server_host_keys=[key],
        process_factory=serve, encoding=None,
    ) as server:
        port = server.get_port()
        (root / "hosts").write_bytes(f"[127.0.0.1]:{port} ".encode() + key.export_public_key())
        (root / "conf").write_text(
            f"Host fixture\n HostName 127.0.0.1\n Port {port}\n IdentityFile {root}/key\n"
            f" IdentitiesOnly yes\n UserKnownHostsFile {root}/hosts\n"
        )
        (root / "ssh").write_text(f'#!/bin/sh\nexec /usr/bin/ssh -F {root}/conf "$@"\n')
        (root / "ssh").chmod(0o700)
        env = dict(os.environ, PATH=str(root) + ":" + os.environ["PATH"],
                   RELAY_HOME=str(root / "Application Support" / "relay"))

        async def run(*args, fail=False):
            child = await asyncio.create_subprocess_exec(
                relay, *args, env=env, stdout=asyncio.subprocess.PIPE
            )
            output, _ = await asyncio.wait_for(child.communicate(), 10)
            assert (child.returncode != 0) == fail, args
            if not fail:
                return json.loads(output)

        await run("add", "win", "--ssh", "fixture")
        await run("login", "win", "--windows")
        try:
            assert (await run("login", "win", "--windows"))["reused"]
            await run("login", "win", fail=True)
            for _ in range(2):
                assert (await run("connect", "win"))["hostname"] == "fixture"
            assert len(connections) == 1
            assert commands == [r'"%LOCALAPPDATA%\Programs\Relay\relay.exe" bridge --stdio'] * 2
        finally:
            await run("logout", "win")
        await asyncio.wait_for(connections[0].wait_closed(), 5)
        await run("login", "win")
        try:
            assert (await run("connect", "win"))["hostname"] == "fixture"
            assert len(connections) == 2 and commands[-1] == "relay bridge --stdio"
        finally:
            await run("remove", "win")
        await asyncio.wait_for(connections[-1].wait_closed(), 5)
        print("SSH reuse, Windows bridge selection, logout and profile removal passed")


with tempfile.TemporaryDirectory(dir="/tmp") as tmp:
    asyncio.run(test(Path(tmp)))
