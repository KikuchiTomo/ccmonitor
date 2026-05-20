#!/usr/bin/env sh
# ccmonitor installer
#
# Usage:
#   curl -fsSL https://raw.githubusercontent.com/<owner>/ccmonitor/main/scripts/install.sh | sh
#   ./install.sh --prefix ~/.local --version v0.1.0
#
# Skips the download if the installed binary is already at the target version.

set -eu

REPO="${CCMONITOR_REPO:-KikuchiTomo/ccmonitor}"
PREFIX="${HOME}/.local"
VERSION=""

while [ "$#" -gt 0 ]; do
    case "$1" in
        --prefix) PREFIX="$2"; shift 2 ;;
        --version) VERSION="$2"; shift 2 ;;
        --repo) REPO="$2"; shift 2 ;;
        -h|--help)
            sed -n '2,9p' "$0"
            exit 0
            ;;
        *) echo "unknown flag: $1" >&2; exit 2 ;;
    esac
done

uname_s="$(uname -s)"
uname_m="$(uname -m)"

case "$uname_s-$uname_m" in
    Linux-x86_64)         target="x86_64-unknown-linux-gnu" ;;
    Linux-aarch64|Linux-arm64) target="aarch64-unknown-linux-gnu" ;;
    Darwin-arm64)         target="aarch64-apple-darwin" ;;
    Darwin-x86_64)
        echo "ccmonitor: no x86_64 macOS build is published; install on Apple Silicon or build from source." >&2
        exit 1
        ;;
    *)
        echo "ccmonitor: unsupported platform: $uname_s-$uname_m" >&2
        exit 1
        ;;
esac

if [ -z "$VERSION" ]; then
    if command -v curl >/dev/null 2>&1; then
        VERSION="$(curl -fsSL "https://api.github.com/repos/${REPO}/releases/latest" | \
            sed -n 's/.*"tag_name": *"\([^"]*\)".*/\1/p' | head -n1)"
    else
        echo "ccmonitor: curl is required" >&2
        exit 1
    fi
fi

if [ -z "$VERSION" ]; then
    echo "ccmonitor: failed to resolve latest version" >&2
    exit 1
fi

bin_path="${PREFIX}/bin/ccmonitor"
if [ -x "$bin_path" ]; then
    current="$("$bin_path" --version 2>/dev/null | awk '{print $NF}' || true)"
    want="${VERSION#v}"
    if [ "$current" = "$want" ]; then
        echo "ccmonitor ${VERSION} already installed at ${bin_path}"
        exit 0
    fi
fi

name="ccmonitor-${VERSION#v}-${target}"
url="https://github.com/${REPO}/releases/download/${VERSION}/${name}.tar.gz"

tmpdir="$(mktemp -d)"
trap 'rm -rf "$tmpdir"' EXIT

echo "downloading ${url}"
curl -fsSL "$url" -o "${tmpdir}/pkg.tar.gz"
tar -xzf "${tmpdir}/pkg.tar.gz" -C "$tmpdir"

mkdir -p "${PREFIX}/bin"
install -m 0755 "${tmpdir}/${name}/ccmonitor" "${bin_path}"
echo "installed ${VERSION} to ${bin_path}"

case ":${PATH}:" in
    *":${PREFIX}/bin:"*) ;;
    *)
        echo
        echo "warning: ${PREFIX}/bin is not on your PATH"
        echo "  add it with:  export PATH=\"${PREFIX}/bin:\$PATH\""
        ;;
esac
