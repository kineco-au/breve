#!/bin/sh
# Installs breve and breve-render from a release, without Docker or Rust
# (story 098). Run with:  curl -fsSL https://github.com/kineco-au/breve/releases/latest/download/install.sh | sh
#
#   BREVE_VERSION   a release, such as 0.1.0 (default: the latest)
#   BREVE_ARCHIVE   install this archive instead of downloading one
#   BREVE_PREFIX    where it is unpacked (default: ~/.local/share/breve)
#   BREVE_BIN       where breve and breve-render are linked (default: ~/.local/bin)
#
#   sh install.sh --uninstall   removes them
set -eu

repo="https://github.com/kineco-au/breve"
prefix="${BREVE_PREFIX:-$HOME/.local/share/breve}"
bin="${BREVE_BIN:-$HOME/.local/bin}"

say() { printf 'breve: %s\n' "$*"; }
fail() { printf 'breve: %s\n' "$*" >&2; exit 1; }

if [ "${1:-}" = "--uninstall" ]; then
    for cmd in breve breve-render; do
        if [ -L "$bin/$cmd" ]; then rm -f "$bin/$cmd"; fi
    done
    rm -rf "$prefix"
    say "removed $prefix and the links in $bin"
    exit 0
fi

case "$(uname -s)-$(uname -m)" in
    Linux-x86_64 | Linux-amd64) platform=linux-x86_64 ;;
    Linux-aarch64 | Linux-arm64) platform=linux-arm64 ;;
    Darwin-*) platform=macos-universal ;;
    *) fail "no release for $(uname -s) $(uname -m); see $repo for building from source" ;;
esac
archive_name="breve-$platform.tar.gz"

fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL -o "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q -O "$2" "$1"
    else
        fail "needs curl or wget to download"
    fi
}

sha256() {
    if command -v sha256sum >/dev/null 2>&1; then
        sha256sum "$1" | cut -d ' ' -f 1
    elif command -v shasum >/dev/null 2>&1; then
        shasum -a 256 "$1" | cut -d ' ' -f 1
    else
        fail "needs sha256sum or shasum to check the download"
    fi
}

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

if [ -n "${BREVE_ARCHIVE:-}" ]; then
    [ -f "$BREVE_ARCHIVE" ] || fail "no archive at $BREVE_ARCHIVE"
    cp "$BREVE_ARCHIVE" "$work/$archive_name"
    sums="$(dirname "$BREVE_ARCHIVE")/SHA256SUMS"
    if [ -f "$sums" ]; then cp "$sums" "$work/SHA256SUMS"; fi
else
    if [ -n "${BREVE_VERSION:-}" ]; then
        base="$repo/releases/download/v${BREVE_VERSION#v}"
    else
        base="$repo/releases/latest/download"
    fi
    say "downloading $archive_name"
    fetch "$base/$archive_name" "$work/$archive_name" \
        || fail "could not download $base/$archive_name"
    fetch "$base/SHA256SUMS" "$work/SHA256SUMS" \
        || fail "could not download $base/SHA256SUMS"
fi

if [ -f "$work/SHA256SUMS" ]; then
    expected="$(grep " $archive_name\$" "$work/SHA256SUMS" | cut -d ' ' -f 1)"
    [ -n "$expected" ] || fail "SHA256SUMS has no entry for $archive_name"
    [ "$(sha256 "$work/$archive_name")" = "$expected" ] \
        || fail "$archive_name does not match its checksum"
elif [ -z "${BREVE_ARCHIVE:-}" ]; then
    fail "no checksums to check the download against"
fi

mkdir -p "$work/unpacked"
tar -xzf "$work/$archive_name" -C "$work/unpacked"
[ -x "$work/unpacked/bin/breve" ] || fail "$archive_name holds no bin/breve"

# Run both commands from the unpacked archive before touching an install, so
# that one that cannot run here (too old a glibc) leaves the old one as it was.
for cmd in breve breve-render; do
    if ! "$work/unpacked/bin/$cmd" --version >"$work/out" 2>"$work/err"; then
        why="$(head -n 1 "$work/err")"
        case "$platform" in
            linux-*) fail "$cmd does not run here: it needs glibc 2.36 or later (Debian 12, Ubuntu 24.04, Fedora 37, RHEL 10 and later; on Windows, a WSL 2 distribution as new). $why" ;;
            *) fail "$cmd does not run here: $why" ;;
        esac
    fi
done
version="$("$work/unpacked/bin/breve" --version)"

# Replace the old install whole, so that a failure above leaves it as it was.
mkdir -p "$(dirname "$prefix")" "$bin"
rm -rf "$prefix.old"
if [ -e "$prefix" ]; then mv "$prefix" "$prefix.old"; fi
mv "$work/unpacked" "$prefix"
rm -rf "$prefix.old"
for cmd in breve breve-render; do
    ln -sf "$prefix/bin/$cmd" "$bin/$cmd"
done

say "installed $version into $prefix"
say "linked breve and breve-render into $bin"
case ":$PATH:" in
    *":$bin:"*) ;;
    *) say "$bin is not on your PATH: add it, for example in ~/.profile: export PATH=\"$bin:\$PATH\"" ;;
esac
