#!/bin/sh
# svgvet installer for macOS/Linux. Short on purpose: read it before piping to sh.
# Downloads the latest GitHub Release asset, verifies SHA256 against
# SHA256SUMS.txt, installs to ~/.local/bin (no sudo, no telemetry).
# Overrides: SVGVET_VERSION=vX.Y.Z  SVGVET_INSTALL_DIR=/path
set -eu
NAME="svgvet"
REPO="xiaoyuzhou21/svgvet"
os=$(uname -s); arch=$(uname -m)
TAG="${SVGVET_VERSION:-}"
if [ -z "$TAG" ]; then
  TAG=$(curl -fsSLI -o /dev/null -w '%{url_effective}'     "https://github.com/$REPO/releases/latest" | sed 's|.*/tag/||')
fi
[ -n "$TAG" ] || { echo "error: could not resolve latest release tag" >&2; exit 1; }
case "$os-$arch" in
  Darwin-arm64) asset="${NAME}-${TAG}-aarch64-apple-darwin.tar.gz" ;;
  Darwin-x86_64) asset="${NAME}-${TAG}-x86_64-apple-darwin.tar.gz" ;;
  Linux-aarch64|Linux-arm64) asset="${NAME}-${TAG}-aarch64-unknown-linux-gnu.tar.gz" ;;
  Linux-x86_64) asset="${NAME}-${TAG}-x86_64-unknown-linux-gnu.tar.gz" ;;
  *) echo "error: unsupported platform $os-$arch; see https://github.com/$REPO/releases" >&2; exit 1 ;;
esac
base="https://github.com/$REPO/releases/download/$TAG"
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
echo "Downloading $asset ($TAG) ..."
curl -fSL "$base/$asset" -o "$tmp/$asset"
curl -fSL "$base/SHA256SUMS.txt" -o "$tmp/SHA256SUMS.txt"
expected=$(grep "  $asset\$" "$tmp/SHA256SUMS.txt" | awk '{print $1}' | head -n 1)
[ -n "$expected" ] || { echo "error: $asset not listed in SHA256SUMS.txt" >&2; exit 1; }
if command -v sha256sum >/dev/null 2>&1; then
  actual=$(sha256sum "$tmp/$asset" | awk '{print $1}')
else
  actual=$(shasum -a 256 "$tmp/$asset" | awk '{print $1}')
fi
[ "$actual" = "$expected" ] || { echo "error: SHA256 mismatch for $asset" >&2; exit 1; }
echo "SHA256 verified."
tar -xzf "$tmp/$asset" -C "$tmp"
bin=$(find "$tmp" -type f -name "$NAME" | head -n 1)
[ -n "$bin" ] || { echo "error: binary $NAME not found in $asset" >&2; exit 1; }
cp "$bin" "$tmp/$NAME.bin" && mv "$tmp/$NAME.bin" "$tmp/$NAME"
dir="${SVGVET_INSTALL_DIR:-$HOME/.local/bin}"
mkdir -p "$dir"
install -m 755 "$tmp/$NAME" "$dir/$NAME" 2>/dev/null || { cp "$tmp/$NAME" "$dir/$NAME" && chmod 755 "$dir/$NAME"; }
echo "Installed: $dir/$NAME"
case ":$PATH:" in
  *":$dir:"*) ;;
  *) echo "Note: $dir is not on your PATH. Add: export PATH=\"$dir:\$PATH\"" ;;
esac
"$dir/$NAME" --version
