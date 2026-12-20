#!/bin/sh
# Pack a release archive from a built binary:
# marg-<version>-linux-<arch>.tar.gz with the binary, install script, man
# page, desktop entry, icons, README, LICENSE and third-party notices, and
# a .sha256 file next to it.
#
#   scripts/package.sh target/dist/marg [outdir]
set -eu

binary=${1:?usage: scripts/package.sh <binary> [outdir]}
out=${2:-.}
root=$(cd "$(dirname "$0")/.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -1)
name=marg-$version-linux-$(uname -m)

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
dir=$tmp/$name
mkdir "$dir"
install -m 755 "$binary" "$dir/marg"
install -m 755 "$root/scripts/install.sh" "$dir/install.sh"
for f in crates/marg/assets/marg.desktop crates/marg/assets/marg.svg \
    crates/marg/assets/marg-256.png docs/marg.1 README.md CHANGELOG.md LICENSE \
    THIRD_PARTY_NOTICES.md; do
    install -m 644 "$root/$f" "$dir/$(basename "$f")"
done

mkdir -p "$out"
out=$(cd "$out" && pwd)
# Same archive for the same files: fixed owner, order and times.
tar -C "$tmp" --owner=0 --group=0 --numeric-owner --sort=name \
    --mtime="@${SOURCE_DATE_EPOCH:-0}" -czf "$out/$name.tar.gz" "$name"
(cd "$out" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$out/$name.tar.gz"
