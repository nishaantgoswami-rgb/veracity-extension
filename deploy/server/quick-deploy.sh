#!/bin/bash
# Quick deploy veracity-api to VPS
# Usage: ./deploy/server/quick-deploy.sh
#
# NOTE: This script predates the Docker Compose architecture and targets the
# legacy bare-metal Community Notes (VCN) service on mahakalp.dev.
# It needs to be updated or replaced for the current Docker Compose deployment.
# See docker-compose.yml for the current architecture.

set -e

# REDACTED: hardcoded production IP removed — set REMOTE_HOST in your environment
# e.g. export REMOTE_HOST=your-server.example.com
VPS_HOST="${REMOTE_USER:-deploy}@${REMOTE_HOST:?Set REMOTE_HOST env var}"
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
