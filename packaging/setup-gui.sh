#!/bin/sh
set -eu
root=$(CDPATH= cd "$(dirname "$0")" && pwd)
prefix=${1:-${XDG_DATA_HOME:-$HOME/.local/share}/tick}
exec "$root/tick-setup-gui" "$root/payload" "$root/setup.gld" "$prefix" --worker "$root/tick-setup"
