#!/bin/bash
# Veracity development launcher
# Sets environment variables to fix WebKitGTK issues on Linux/Wayland

# Detect Wayland and set workarounds
if [ "$XDG_SESSION_TYPE" = "wayland" ]; then
    echo "Detected Wayland session, applying WebKitGTK workarounds..."
    export WEBKIT_DISABLE_DMABUF_RENDERER=1
fi

cd "$(dirname "$0")/../crates/desktop" || exit 1
cargo tauri dev "$@"
