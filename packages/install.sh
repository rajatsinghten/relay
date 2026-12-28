#!/bin/sh
set -eu
cd "$(dirname "$0")"
case "$(uname -s)" in
    Darwin) hash=$(shasum -a 256 relay) ;;
    Linux) hash=$(sha256sum relay) ;;
    *) echo "Unsupported platform." >&2; exit 1 ;;
esac
[ "${hash%% *}" = "BINARYHASH" ] || { echo "Unexpected Relay checksum." >&2; exit 1; }
dir="$HOME/.local/bin"
mkdir -p "$dir"
if [ -e "$dir/relay" ] && ! cmp -s relay "$dir/relay"; then
    backup=$(mktemp "$dir/relay.backup.XXXXXX")
    cp -p "$dir/relay" "$backup"
    echo "Previous version saved in $backup"
fi
stage=$(mktemp "$dir/relay.install.XXXXXX")
trap 'rm -f "$stage"' EXIT
install -m 755 relay "$stage"
mv -f "$stage" "$dir/relay"
echo "Relay installed in $dir"
case ":$PATH:" in
    *:"$dir":*) ;;
    *) echo 'Add this line to your shell profile to use relay anywhere'
       echo 'export PATH="$HOME/.local/bin:$PATH"' ;;
esac
if [ -t 0 ] && [ -t 1 ]; then
    "$dir/relay" setup
else
    echo "Open Relay in a terminal and select Set up SSH."
fi
