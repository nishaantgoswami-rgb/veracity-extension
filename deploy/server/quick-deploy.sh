#!/bin/bash
# Quick deploy veracity-api to VPS
# Usage: ./deploy/server/quick-deploy.sh

set -e

VPS_HOST="deploy@109.205.181.142"
VPS_DIR="~/veracity"
PROJECT_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"

cd "$PROJECT_ROOT"

echo "=== Building release ==="
cargo build -p veracity-api --release

echo ""
echo "=== Uploading to VPS ==="
scp target/release/veracity-api ${VPS_HOST}:${VPS_DIR}/veracity-api-new

echo ""
echo "=== Deploying on VPS (sudo password required) ==="
ssh -t ${VPS_HOST} "${VPS_DIR}/deploy.sh"
