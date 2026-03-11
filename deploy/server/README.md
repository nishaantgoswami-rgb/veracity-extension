# Veracity Community Notes API Server Deployment

> **LEGACY** — This directory contains deployment scripts for the old bare-metal
> Community Notes (VCN) service previously hosted at `vcn.mahakalp.dev`
> (now `notes.veracity.life`). The service has been consolidated into the main
> `api` container in `docker-compose.yml`. These scripts need to be updated or
> replaced before reuse.

Deployment configuration for hosting the Community Notes API on a VPS.

## Prerequisites

- Ubuntu VPS (tested on 22.04+)
- Caddy 2.x installed and running
- SSH access with sudo privileges
- Domain pointing to VPS: `vcn.mahakalp.dev`

## Quick Deploy

### First-time setup

```bash
# Set environment variables
export REMOTE_USER=your-username
export REMOTE_HOST=your-server.example.com

# Run initial deployment
./deploy.sh --initial
```

### Update deployment

```bash
./deploy.sh
```

## Manual Setup

### 1. Create system user

```bash
sudo useradd --system --shell /usr/sbin/nologin --home-dir /opt/veracity veracity
```

### 2. Create directories

```bash
sudo mkdir -p /opt/veracity
sudo mkdir -p /var/lib/veracity
sudo mkdir -p /etc/veracity
sudo chown -R veracity:veracity /opt/veracity /var/lib/veracity
```

### 3. Build and copy binary

```bash
# On build machine
cargo build --release -p veracity-server

# Copy to server
scp target/release/veracity-server user@server:/opt/veracity/
```

### 4. Install systemd service

```bash
sudo cp veracity-server.service /etc/systemd/system/
sudo systemctl daemon-reload
sudo systemctl enable veracity-server
sudo systemctl start veracity-server
```

### 5. Configure Caddy

Add to your Caddyfile or import:

```bash
sudo cp Caddyfile /etc/caddy/sites-available/vcn.mahakalp.dev
cd /etc/caddy/sites-enabled
sudo ln -s ../sites-available/vcn.mahakalp.dev
sudo systemctl reload caddy
```

## Configuration

### Environment Variables

Create `/etc/veracity/server.env`:

```bash
# Optional: API key for premium features
VCN_API_KEY=your-secret-key

# Override defaults if needed
# VCN_HOST=127.0.0.1
# VCN_PORT=8080
# VCN_DATABASE_PATH=/var/lib/veracity/community_notes.db
```

Secure the file:

```bash
sudo chmod 600 /etc/veracity/server.env
sudo chown veracity:veracity /etc/veracity/server.env
```

## Operations

### Initial Data Sync

The server will automatically sync Community Notes data every 24 hours. To trigger a manual sync:

```bash
# Via API
curl -X POST https://vcn.mahakalp.dev/v1/sync

# Or run sync-only mode
/opt/veracity/veracity-server --sync-only
```

### View logs

```bash
# Service logs
sudo journalctl -u veracity-server -f

# Access logs (Caddy)
sudo tail -f /var/log/caddy/vcn.mahakalp.dev.log
```

### Check status

```bash
sudo systemctl status veracity-server

# Health check
curl https://vcn.mahakalp.dev/health

# Stats
curl https://vcn.mahakalp.dev/v1/stats
```

### Restart service

```bash
sudo systemctl restart veracity-server
```

## API Endpoints

| Endpoint | Method | Description |
|----------|--------|-------------|
| `/health` | GET | Health check |
| `/v1/notes?url=<url>` | GET | Lookup community notes by URL |
| `/v1/stats` | GET | Database statistics |
| `/v1/sync` | POST | Trigger data sync |

## Resource Usage

- **Memory**: ~100-200MB typical, 512MB limit
- **CPU**: Minimal (mostly I/O bound)
- **Disk**: ~1-2GB for full database
- **Network**: Daily sync downloads ~50-100MB compressed

## Troubleshooting

### Service won't start

```bash
sudo journalctl -u veracity-server -n 100 --no-pager
```

Common issues:
- Database directory not writable
- Port already in use
- Missing environment file

### Sync fails

```bash
# Check if X Community Notes data is available
curl -I https://ton.twimg.com/birdwatch-public-data/2026/01/13/notes/notes-00000.tsv.gz
```

Data may have 1-2 day delay. The server automatically tries the last 7 days.

### 502 Bad Gateway

Caddy can't reach the backend:
1. Check if service is running: `sudo systemctl status veracity-server`
2. Check if port is correct in Caddyfile
3. Check firewall rules
