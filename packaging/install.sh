#!/bin/sh
set -eu
if [ "$(uname -s)" != Linux ] || [ "$(uname -m)" != x86_64 ]; then
    echo "This Tick Setup package requires Linux x86_64." >&2; exit 2
fi
base=$(CDPATH= cd "$(dirname "$0")" && pwd)
if [ -x "$base/tick-setup" ] && [ -f "$base/payload/setup.manifest" ]; then
    exec "$base/tick-setup" install --source "$base/payload" --path "$@"
fi
if [ "$#" -lt 4 ]; then
    echo "Usage: sh install.sh --archive FILE|--url HTTPS_URL --sha256 SHA256 [setup options]" >&2
    exit 2
fi
mode=$1; input=$2; shift 2
[ "$1" = --sha256 ] || exit 2
digest=$2; shift 2
case "$digest" in *[!0123456789abcdefABCDEF]*) exit 2;; esac
[ "${#digest}" = 64 ] || exit 2
temp=$(mktemp -d)
trap 'rm -rf "$temp"' EXIT HUP INT TERM
case "$mode" in
  --archive) cp -- "$input" "$temp/setup.tar.gz";;
  --url)
    case "$input" in https://*) ;; *) exit 2;; esac
    curl --fail --location --proto '=https' --proto-redir '=https' --retry 2 --output "$temp/setup.tar.gz" "$input";;
  *) exit 2;;
esac
printf '%s  %s\n' "$digest" "$temp/setup.tar.gz" | sha256sum -c -
tar -xzf "$temp/setup.tar.gz" -C "$temp"
"$temp/Tick-Setup/tick-setup" install --source "$temp/Tick-Setup/payload" --path "$@"
