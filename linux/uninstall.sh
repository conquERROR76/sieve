#!/bin/sh
set -eu
[ "$(id -u)" = 0 ] || { echo "Run with sudo" >&2; exit 1; }
dst=/usr/local/bin/sieve-linux
if [ ! -x "$dst" ] || [ -L "$dst" ]; then
    echo "Missing or unexpected binary. Inspect $dst and /etc/resolv.conf.sieve-backup." >&2
    exit 1
fi
"$dst" --uninstall-service
"$dst" --restore-dns
rm -- "$dst"
echo "Sieve Linux uninstalled. Settings and diagnostic data retained."
