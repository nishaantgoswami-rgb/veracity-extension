#!/bin/bash
# Deployment script for Veracity Community Notes API Server
# Target: Ubuntu VPS with Caddy already running
#
# Usage:
#   ./deploy.sh [--initial]   # First-time setup
#   ./deploy.sh               # Update deployment

set -euo pipefail

# Configuration
REMOTE_USER="${REMOTE_USER:-veracity}"
REMOTE_HOST="${REMOTE_HOST:-mahakalp.dev}"
INSTALL_DIR="/opt/veracity"
DATA_DIR="/var/lib/veracity"
CONFIG_DIR="/etc/veracity"
BINARY_NAME="veracity-server"

# Colors
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

log_info() { echo -e "${GREEN}[INFO]${NC} $1"; }
log_warn() { echo -e "${YELLOW}[WARN]${NC} $1"; }
log_error() { echo -e "${RED}[ERROR]${NC} $1"; }

# Check if this is initial setup
INITIAL_SETUP=false
if [[ "${1:-}" == "--initial" ]]; then
    INITIAL_SETUP=true
fi

# Build release binary
log_info "Building release binary..."
cd "$(dirname "$0")/../.."
cargo build --release -p veracity-server

BINARY_PATH="target/release/${BINARY_NAME}"
if [[ ! -f "$BINARY_PATH" ]]; then
    log_error "Binary not found at $BINARY_PATH"
    exit 1
fi

log_info "Binary size: $(du -h "$BINARY_PATH" | cut -f1)"

# Initial setup on remote (first-time only)
if [[ "$INITIAL_SETUP" == "true" ]]; then
    log_info "Running initial setup on remote server..."
    
    ssh "${REMOTE_USER}@${REMOTE_HOST}" bash << 'REMOTE_INIT'
set -euo pipefail

# Create veracity user if doesn't exist
if ! id -u veracity &>/dev/null; then
    sudo useradd --system --shell /usr/sbin/nologin --home-dir /opt/veracity veracity
fi

# Create directories
sudo mkdir -p /opt/veracity
sudo mkdir -p /var/lib/veracity
sudo mkdir -p /etc/veracity
sudo mkdir -p /var/log/caddy

# Set permissions
sudo chown -R veracity:veracity /opt/veracity
sudo chown -R veracity:veracity /var/lib/veracity
sudo chown veracity:veracity /etc/veracity
sudo chmod 750 /etc/veracity

echo "Initial setup complete"
REMOTE_INIT
fi

# Copy binary to remote
log_info "Copying binary to remote server..."
scp "$BINARY_PATH" "${REMOTE_USER}@${REMOTE_HOST}:/tmp/${BINARY_NAME}"

# Copy systemd service file
log_info "Copying systemd service file..."
scp "deploy/server/veracity-server.service" "${REMOTE_USER}@${REMOTE_HOST}:/tmp/veracity-server.service"

# Deploy on remote
log_info "Deploying on remote server..."
ssh "${REMOTE_USER}@${REMOTE_HOST}" bash << REMOTE_DEPLOY
set -euo pipefail

# Stop service if running
if systemctl is-active --quiet veracity-server; then
    echo "Stopping veracity-server..."
    sudo systemctl stop veracity-server
fi

# Install binary
sudo mv /tmp/${BINARY_NAME} ${INSTALL_DIR}/${BINARY_NAME}
sudo chown veracity:veracity ${INSTALL_DIR}/${BINARY_NAME}
sudo chmod 755 ${INSTALL_DIR}/${BINARY_NAME}

# Install service file
sudo mv /tmp/veracity-server.service /etc/systemd/system/veracity-server.service
sudo systemctl daemon-reload

# Enable and start service
sudo systemctl enable veracity-server
sudo systemctl start veracity-server

# Check status
sleep 2
if systemctl is-active --quiet veracity-server; then
    echo "veracity-server is running"
    sudo systemctl status veracity-server --no-pager -l
else
    echo "ERROR: veracity-server failed to start"
    sudo journalctl -u veracity-server -n 50 --no-pager
    exit 1
fi
REMOTE_DEPLOY

log_info "Deployment complete!"
log_info "Check status: ssh ${REMOTE_USER}@${REMOTE_HOST} 'sudo systemctl status veracity-server'"
log_info "View logs: ssh ${REMOTE_USER}@${REMOTE_HOST} 'sudo journalctl -u veracity-server -f'"
