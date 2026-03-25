#!/usr/bin/env bash
# Cognee REST API client for swarm engine
# Source this file from engine.sh or run.sh
# All functions fail-open: return empty string if cognee is unavailable

COGNEE_URL="${COGNEE_URL:-http://localhost:8000}"
COGNEE_TIMEOUT="${COGNEE_TIMEOUT:-10}"  # curl timeout in seconds

# Check if cognee is reachable. Returns 0 if healthy, 1 otherwise.
cognee_health() {
  curl -sf --max-time "$COGNEE_TIMEOUT" "${COGNEE_URL}/health" >/dev/null 2>&1
}

# Add a document to a dataset.
# Usage: cognee_add <dataset_name> <file_path_or_text>
# Returns: empty on failure (fail-open)
cognee_add() {
  local dataset="$1" content="$2"
  # If content is a file path, use file upload; otherwise POST text
  if [[ -f "$content" ]]; then
    curl -sf --max-time 30 \
      -X POST "${COGNEE_URL}/add" \
      -F "datasetName=${dataset}" \
      -F "file=@${content}" 2>/dev/null || true
  else
    curl -sf --max-time 30 \
      -X POST "${COGNEE_URL}/add" \
      -H "Content-Type: application/json" \
      -d "{\"datasetName\": \"${dataset}\", \"data\": $(echo "$content" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read()))')}" 2>/dev/null || true
  fi
}

# Run cognify on a dataset (triggers entity extraction + graph construction).
# Usage: cognee_cognify <dataset_name>
# Returns: empty on failure (fail-open)
cognee_cognify() {
  local dataset="$1"
  curl -sf --max-time 120 \
    -X POST "${COGNEE_URL}/cognify" \
    -H "Content-Type: application/json" \
    -d "{\"datasetName\": \"${dataset}\"}" 2>/dev/null || true
}

# Search the knowledge graph.
# Usage: cognee_search <query> [dataset_name]
# Returns: JSON results on stdout, empty on failure (fail-open)
cognee_search() {
  local query="$1" dataset="${2:-}"
  local body="{\"query\": $(echo "$query" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read()))')}"
  if [[ -n "$dataset" ]]; then
    body="{\"query\": $(echo "$query" | python3 -c 'import json,sys; print(json.dumps(sys.stdin.read()))'), \"datasetName\": \"${dataset}\"}"
  fi
  curl -sf --max-time "$COGNEE_TIMEOUT" \
    -X GET "${COGNEE_URL}/search" \
    -H "Content-Type: application/json" \
    -d "$body" 2>/dev/null || echo ""
}
