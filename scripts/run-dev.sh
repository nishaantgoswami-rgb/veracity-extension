#!/bin/bash
# Veracity development launcher

cd "$(dirname "$0")/../crates/desktop" || exit 1
cargo tauri dev "$@"
