#!/bin/sh
# Disposable Linux container only. Never run this script on a host.
set -eu
test -f /.dockerenv && test "${RELAY_DISPOSABLE:-}" = yes || exit 2
cd /work
install -m755 target/debug/relay /usr/local/bin/relay
id relayowner >/dev/null 2>&1 || useradd -m -u 19001 relayowner
id relayguest >/dev/null 2>&1 || useradd -M -d /var/empty -s /bin/sh -p '*' -u 19002 relayguest
mkdir -p /run/sshd /var/empty /root/.ssh
chmod 700 /root/.ssh
if ! test -e /root/.ssh/key; then ssh-keygen -q -t ed25519 -N '' -f /root/.ssh/key; fi
printf 'restrict %s\n' "$(cat /root/.ssh/key.pub)" >/etc/ssh/relayguest.keys
chmod 644 /etc/ssh/relayguest.keys
sed 's/OWNER_UID/19001/;s/^Port 2222/ListenAddress 127.0.0.1\nPort 2222/' deploy/sshd_config.restricted >/etc/ssh/relay-test
sh deploy/check-sshd.sh /etc/ssh/relay-test 19001
/usr/sbin/sshd -f /etc/ssh/relay-test -E /tmp/sshd.log
sed 's/^/[127.0.0.1]:2222 /' /etc/ssh/ssh_host_ed25519_key.pub >/root/.ssh/known_hosts
cat >/root/.ssh/config <<'CFG'
Host restricted
 Hostname 127.0.0.1
 Port 2222
 User relayguest
 IdentityFile /root/.ssh/key
 IdentitiesOnly yes
 StrictHostKeyChecking yes
CFG
runuser -u relayowner -- relay gate >/tmp/gate.log 2>&1 &
trap 'kill "$!" "$(cat /run/relay-restricted.pid)" 2>/dev/null || true' EXIT
sleep .3
python3 tests/gate.py
