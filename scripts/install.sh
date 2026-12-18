#!/usr/bin/env bash
set -euo pipefail

# Install Cyberpunk Studio + CLI + pixel-art icons + desktop entry for the current user.

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PREFIX="${PREFIX:-$HOME/.local}"
BIN_DIR="$PREFIX/bin"
APP_DIR="$PREFIX/share/applications"
ICON_BASE="$PREFIX/share/icons/hicolor"
ICON_SRC="$REPO_ROOT/crates/cyberpunk-studio/assets/icons"
DESKTOP_SRC="$REPO_ROOT/packaging/cyberpunk-studio.desktop"

SKIP_BUILD=0
for arg in "$@"; do
    case "$arg" in
        --skip-build) SKIP_BUILD=1 ;;
        -h|--help)
            echo "Usage: ./scripts/install.sh [--skip-build]"
            echo "Installs cyberpunk-studio, cyberpunk-cli, icons, and desktop entry into \$PREFIX (default: ~/.local)."
            exit 0
            ;;
        *)
            echo "Unknown option: $arg" >&2
            exit 1
            ;;
    esac
done

echo "==> Installing Cyberpunk Studio to $PREFIX"

# 1. Ensure icons exist (generate if missing)
if [[ ! -f "$ICON_SRC/icon-256.png" ]]; then
    echo "==> Generating pixel-art icons..."
    python3 "$REPO_ROOT/scripts/generate_icon.py"
fi

# 2. Build release binaries unless skipped
if [[ "$SKIP_BUILD" -eq 0 ]]; then
    if [[ ! -x "$REPO_ROOT/target/release/cyberpunk-studio" || ! -x "$REPO_ROOT/target/release/cyberpunk-cli" ]]; then
        echo "==> Building release binaries..."
        (cd "$REPO_ROOT" && cargo build --release -p cyberpunk-studio -p cyberpunk-cli)
    else
        echo "==> Reusing up-to-date release build (running incremental cargo build)..."
        (cd "$REPO_ROOT" && cargo build --release -p cyberpunk-studio -p cyberpunk-cli)
    fi
fi

# 3. Install binaries
mkdir -p "$BIN_DIR" "$APP_DIR"
install -m 755 "$REPO_ROOT/target/release/cyberpunk-studio" "$BIN_DIR/cyberpunk-studio"
install -m 755 "$REPO_ROOT/target/release/cyberpunk-cli" "$BIN_DIR/cyberpunk-cli"
echo "  Installed binaries to $BIN_DIR"

# 4. Install icons at all standard hicolor sizes
for sz in 16 24 32 48 64 128 256 512; do
    dest="$ICON_BASE/${sz}x${sz}/apps"
    mkdir -p "$dest"
    install -m 644 "$ICON_SRC/icon-${sz}.png" "$dest/cyberpunk-studio.png"
done
mkdir -p "$PREFIX/share/pixmaps"
install -m 644 "$ICON_SRC/icon-256.png" "$PREFIX/share/pixmaps/cyberpunk-studio.png"
echo "  Installed pixel-art icons to $ICON_BASE"

# 5. Install desktop entry pointing directly to the installed binary
sed "s|^Exec=cyberpunk-studio|Exec=$BIN_DIR/cyberpunk-studio|" "$DESKTOP_SRC" > "$APP_DIR/cyberpunk-studio.desktop"
chmod 644 "$APP_DIR/cyberpunk-studio.desktop"
echo "  Installed desktop launcher to $APP_DIR/cyberpunk-studio.desktop"

# 6. Refresh desktop / icon caches when tools are available
if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$ICON_BASE" >/dev/null 2>&1 || true
fi

echo "==> Cyberpunk Studio installed!"
echo "    App:      $BIN_DIR/cyberpunk-studio"
echo "    CLI:      $BIN_DIR/cyberpunk-cli"
echo "    Launcher: $APP_DIR/cyberpunk-studio.desktop"
if [[ ":$PATH:" != *":$BIN_DIR:"* ]]; then
    echo "    Note: add $BIN_DIR to your PATH to run 'cyberpunk-studio' and 'cyberpunk-cli' from any shell."
fi
