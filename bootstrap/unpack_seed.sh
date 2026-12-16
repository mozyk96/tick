#!/bin/sh
# Only run in a private scratch directory.
set -eu
seed_dir=$(CDPATH= cd "$(dirname "$0")/seed" && pwd)
name=$1
zstd -dq -c "$seed_dir/$name.zst" > "$name"
checksum=$(sha256sum "$name")
if ! grep -Fxq "$checksum" "$seed_dir/SHA256SUMS"; then
    echo "bootstrap: seed SHA-256 mismatch for $name" >&2
    exit 1
fi
chmod 755 "$name"
