#!/bin/sh
# Validate the effective policy before starting a dedicated instance.
set -eu
file=${1:?sshd configuration required}
owner=${2:?receiver uid required}
case "$owner" in 0|*[!0-9]*) exit 2;; esac
/usr/sbin/sshd -t -f "$file"
effective=$(/usr/sbin/sshd -T -f "$file" -C user=relayguest,host=localhost,addr=127.0.0.1)
for rule in 'allowusers relayguest' 'disableforwarding yes' 'permittty no' 'permituserrc no' 'permituserenvironment no' 'authenticationmethods publickey' 'authorizedkeysfile /etc/ssh/relayguest.keys' "forcecommand /usr/local/bin/relay restricted --owner $owner"; do
 printf '%s\n' "$effective" | grep -Fx "$rule" >/dev/null || { echo "Missing $rule" >&2; exit 1; }
done
test "$(stat -c '%u:%a' /etc/ssh/relayguest.keys)" = '0:644'
test "$(grep -c . /etc/ssh/relayguest.keys)" = 1
grep -Eq '^restrict ssh-ed25519 [A-Za-z0-9+/=]+( |$)' /etc/ssh/relayguest.keys
test "$(stat -c '%u:%a' /usr/local/bin/relay)" = '0:755'
test "$(getent passwd relayguest | cut -d: -f7)" = /bin/sh
test "$(id -u relayguest)" != "$owner"
test "$(id -u relayguest)" != 0
