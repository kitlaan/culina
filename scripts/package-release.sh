#!/bin/sh
# Builds the release tarball for one tag: static (musl) binaries, so they
# run on glibc runners and in Alpine images alike, plus the culina-site
# sheets that collections copy next to their pages.
#
#   scripts/package-release.sh v0.2.2 [out-dir]
#
# Writes <out-dir>/culina-<tag>-x86_64-linux-musl.tar.gz and its .sha256
# (in `sha256sum -c` form). out-dir defaults to dist.
set -eu

tag="${1:?usage: $0 <tag> [out-dir]}"
out="${2:-dist}"
target=x86_64-unknown-linux-musl
name="culina-$tag-x86_64-linux-musl"

# A tag that differs from the workspace version would publish binaries
# whose --version disagrees with the release name.
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml | head -n 1)
if [ "$tag" != "v$version" ]; then
    echo "$0: tag $tag does not match the workspace version $version" >&2
    exit 1
fi

cargo build --release --locked --target "$target"

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
mkdir -p "$stage/$name/css"
for bin in culina-site culina-grid culinafmt; do
    cp "target/$target/release/$bin" "$stage/$name/"
done
cp crates/culina-site/css/*.css "$stage/$name/css/"
cp README.md LICENSE "$stage/$name/"

mkdir -p "$out"
tar -C "$stage" -czf "$out/$name.tar.gz" "$name"
(cd "$out" && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
echo "$out/$name.tar.gz"
