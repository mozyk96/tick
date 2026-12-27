#!/bin/bash
# Run with trusted 1.0.0 and 1.1.0 Setup archives.
set -euo pipefail
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
export HOME="$d/home"
export XDG_CONFIG_HOME="$HOME/.config" XDG_DATA_HOME="$HOME/.local/share"
unset TICK TICK_STDLIB
mkdir "$HOME" "$d/old" "$d/new" "$d/mock"
tar -xzf "$1" -C "$d/old"
tar -xzf "$2" -C "$d/new"
prefix="$d/Tick SDK"
tick="$prefix/current/bin/tick"
setup="$d/new/Tick-Setup/tick-setup"
for version in old new; do
    "$d/$version/Tick-Setup/install.sh" --prefix "$prefix" --no-path --no-examples
    "$tick" --version
done
test "$("$tick" --version)" = 'tick 1.1.0'
"$tick" --update --rollback
test "$("$tick" --version)" = 'tick 1.0.0'
"$setup" rollback --prefix "$prefix"
test "$("$tick" --version)" = 'tick 1.1.0'
if "$tick" --update --archive "$2" "$(printf '%064d' 0)"; then exit 1; fi
sha=$(sha256sum "$2" | cut -d' ' -f1)
if "$tick" --update --archive "$2" "$sha"; then exit 1; fi
cat > "$d/mock/curl" <<'MOCK'
#!/bin/bash
set -eu
printf '1.1.0 %064d\n' 0 > "${!#}"
MOCK
chmod +x "$d/mock/curl"
PATH="$d/mock:$PATH" "$tick" --update --check
"$setup" verify --prefix "$prefix"
# Exercise the helper with a real 1.0.0 prefix and pinned local archive.
"$tick" --update --rollback
cp "$d/new/Tick-Setup/payload/bin/tick-update" "$prefix/current/bin/tick-update"
# Simulate a previous SDK that already included the helper.
helper="$prefix/current/bin/tick-update"
printf 'core|%s|bin/tick-update\n' "$(sha256sum "$helper" | cut -d' ' -f1)" >> "$prefix/current/setup.manifest"
"$setup" verify --prefix "$prefix"
"$helper" --archive "$2" "$sha"
test "$("$tick" --version)" = 'tick 1.1.0'
test ! -e "$prefix/current/examples/math.tk"
if grep -q '^examples|' "$prefix/current/setup.manifest"; then exit 1; fi
"$setup" verify --prefix "$prefix"
