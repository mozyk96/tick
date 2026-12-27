#!/bin/bash
set -euo pipefail
c=$(realpath "$1")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export GIT_CONFIG_GLOBAL="$work/gitconfig" GIT_CONFIG_NOSYSTEM=1 GIT_ALLOW_PROTOCOL=file
git init -q "$work/lib"
printf 'public fn answer(): u32 { return 42 }\n' > "$work/lib/module.tk"
"$c" pack demo 1.0.0 "$work/lib/module.tk" "$work/lib/library.tkl" --source
git -C "$work/lib" add module.tk library.tkl
git -C "$work/lib" -c user.name=Test -c user.email=test@example.invalid commit -qm 'test library'
pin=$(git -C "$work/lib" rev-parse HEAD)
sha=$(sha256sum "$work/lib/library.tkl" | cut -d' ' -f1)
git config --file "$GIT_CONFIG_GLOBAL" "url.file://$work/lib.insteadOf" https://github.com/testing/demo
echo 'TICK-REGISTRY-1' > "$work/index"
printf 'demo|1.0.0|https://github.com/testing/demo@%s|%s|MIT\n' "$pin" "$sha" >> "$work/index"
"$c" registry check "$work/index"
cp "$work/index" "$work/duplicate"
tail -1 "$work/index" >> "$work/duplicate"
if "$c" registry check "$work/duplicate"; then exit 1; fi
cd "$work"
"$c" new client
cd client
sed "s/$sha/$(printf '0%.0s' {1..64})/" ../index > ../bad
if "$c" registry add ../bad demo 1.0.0; then exit 1; fi
test ! -e .tick-deps/demo.tkl
sed 's/^demo|/other|/' ../index > ../wrong-name
if "$c" registry add ../wrong-name other 1.0.0; then exit 1; fi
test ! -e .tick-deps/demo.tkl
"$c" registry add ../index demo 1.0.0
printf 'use demo\nfn main(): i32 { return if demo.answer() == 42 { 0 } else { 1 } }\n' > src/main.tk
"$c" run --release
grep -F "$pin" tick.lock
sha256sum project.tkc tick.lock .tick-deps/demo.tkl > ../before
"$c" outdated ../index | grep -Fx 'demo 1.0.0 (no newer version)'
if "$c" outdated ../duplicate; then exit 1; fi
head -1 ../index > ../versions
"$c" outdated ../versions | grep -Fx 'demo 1.0.0 (no stable entry)'
for v in 0.99.99 2.0.0-rc.1 01.99.0 1.10.0 1.9.99 1.10.11 1.10.2 1.10.11+build; do
    tail -1 ../index | sed "s/1\.0\.0/$v/" >> ../versions
done
"$c" outdated ../versions | grep -Fx 'demo 1.0.0 -> 1.10.11'
sha256sum -c ../before
rm "$work/lib/library.tkl"
"$c" pack demo 1.1.0 "$work/lib/module.tk" "$work/lib/library.tkl" --source
git -C "$work/lib" -c user.name=Test -c user.email=test@example.invalid commit -qam upgrade
newpin=$(git -C "$work/lib" rev-parse HEAD)
newsha=$(sha256sum "$work/lib/library.tkl" | cut -d' ' -f1)
printf 'demo|1.1.0|https://github.com/testing/demo@%s|%s|MIT\n' "$newpin" "$newsha" >> ../index
sed "s/$newsha/$sha/" ../index > ../broken
if "$c" update ../broken demo 1.1.0; then exit 1; fi
sha256sum -c ../before
"$c" update ../index demo 1.1.0
grep -F "$newpin" tick.lock
"$c" run --release
if "$c" update ../index demo 1.0.0; then exit 1; fi
grep -F "$newpin" tick.lock
echo invalid >> tick.lock
if "$c" outdated ../versions; then exit 1; fi
