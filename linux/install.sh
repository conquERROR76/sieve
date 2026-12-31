#!/bin/sh
set -eu
case "${1:-}" in
    --service|'') ;;
    *) echo "Usage: sudo sh linux/install.sh [--service]" >&2; exit 2 ;;
esac
[ "$(id -u)" = 0 ] || { echo "Run with sudo" >&2; exit 1; }
dir=$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)
src="$dir/../crates/sieve-linux/target/release/sieve-linux"
[ -f "$src" ] || { echo "Build first: cargo build --release --manifest-path crates/sieve-linux/Cargo.toml" >&2; exit 1; }
dst=/usr/local/bin/sieve-linux
install -D -m 0755 "$src" "$dst"
if [ "${1:-}" = --service ]; then
    "$dst" --install-service
    if systemctl is-active --quiet sieve.service; then
        systemctl restart sieve.service
    fi
    echo "Panel key: sudo cat /var/lib/sieve/panel-18090.key"
else
    echo "Start as your regular user: sieve-linux --run"
fi
echo "Panel: http://127.0.0.1:18090/"
echo "PAC:   http://127.0.0.1:18080/sieve.pac"
