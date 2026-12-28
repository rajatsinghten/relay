# Executed with administrator privileges after the user chooses a role.
set -eu
PATH=/usr/sbin:/usr/bin:/sbin:/bin
export PATH
role=$1
case "$role" in
    client|server) ;;
    *) exit 2 ;;
esac
if [ "$role" = server ] && [ ! -d /run/systemd/system ]; then
    echo "Automatic server startup needs systemd. Configure sshd with your service manager." >&2
    exit 1
fi
if ! command -v ssh >/dev/null || { [ "$role" = server ] && ! command -v sshd >/dev/null; }; then
    if command -v apt-get >/dev/null; then
        set -- openssh-client
        if [ "$role" = server ]; then set -- "$@" openssh-server; fi
        apt-get update
        apt-get install -y "$@"
    elif command -v dnf >/dev/null; then
        set -- openssh-clients
        if [ "$role" = server ]; then set -- "$@" openssh-server; fi
        dnf install -y "$@"
    elif command -v pacman >/dev/null; then
        pacman -S --needed openssh
    elif command -v zypper >/dev/null; then
        zypper install openssh
    else
        echo "Install OpenSSH using your distribution's package manager and retry." >&2
        exit 1
    fi
fi
ssh -V
if [ "$role" = server ]; then
    if systemctl is-active --quiet ssh.socket || systemctl is-active --quiet sshd.socket; then
        exit 0
    fi
    unit=sshd.service
    if [ "$(systemctl show -p LoadState --value ssh.service)" = loaded ]; then
        unit=ssh.service
    fi
    systemctl start "$unit"
    systemctl is-active --quiet "$unit"
fi
