#!/usr/bin/env bash
# ============================================================
# KG Swarm Setup — creates beads from the mol-kg-impl formula
# ============================================================
#
# Run this ONCE before starting the orchestrator.
# Creates beads for each implementation block with correct dependencies.
#
# Usage: ./scripts/swarm/setup.sh [--dry-run]
# ============================================================

set -euo pipefail

PROJECT_DIR="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$PROJECT_DIR"

DRY_RUN=false
[[ "${1:-}" == "--dry-run" ]] && DRY_RUN=true

log() { echo "[setup] $*"; }

# ── Check prerequisites ──
command -v bd >/dev/null 2>&1 || { echo "ERROR: bd (beads) not found"; exit 1; }
command -v opencode >/dev/null 2>&1 || { echo "ERROR: opencode not found"; exit 1; }

# Check spec files exist
SPEC_DIR="specs/kg-implementation"
missing_specs=()
for block in 1 2 3 4 5 6 7; do
  pattern="${SPEC_DIR}/block-${block}-*.md"
  if ! compgen -G "$pattern" > /dev/null 2>&1; then
    missing_specs+=("block-${block}")
  fi
done
if [[ ${#missing_specs[@]} -gt 0 ]]; then
  log "WARNING: Missing spec files for: ${missing_specs[*]}"
  log "  Create specs in $SPEC_DIR before running the orchestrator."
  log "  The orchestrator will skip blocks without specs."
fi

# ── Try pouring the formula first ──
log "Attempting to pour formula mol-kg-impl..."
if bd mol pour mol-kg-impl --dry-run 2>/dev/null; then
  if $DRY_RUN; then
    log "[DRY RUN] Would pour: bd mol pour mol-kg-impl"
  else
    bd mol pour mol-kg-impl 2>/dev/null && {
      log "Formula poured successfully!"
      log "Run: bd list --labels kg  — to see all beads"
      log "Run: ./scripts/swarm/orchestrator.sh  — to start the swarm"
      exit 0
    }
  fi
fi

# ── Fallback: create beads manually ──
log "Formula pour not available — creating beads manually..."

declare -A BEAD_IDS

create_bead() {
  local key="$1"
  local title="$2"
  local description="$3"
  local priority="$4"
  local labels="$5"
  local spec_file="$6"

  if $DRY_RUN; then
    log "[DRY RUN] Would create: $title"
    BEAD_IDS[$key]="dry-run-${key}"
    return
  fi

  local bead_id
  bead_id=$(bd create \
    --title "$title" \
    --description "$description" \
    --type feature \
    --priority "$priority" \
    -l "$labels" \
    --notes "spec_file: ${spec_file}" \
    --silent 2>/dev/null)

  if [[ -n "$bead_id" ]]; then
    BEAD_IDS[$key]="$bead_id"
    log "  Created: $bead_id — $title"
  else
    log "  ERROR: Failed to create bead for $title"
  fi
}

# ── Create blocks ──
log "Creating implementation blocks..."

create_bead "block-1" \
  "TypeDB Client Foundation (crates/typedb)" \
  "Create shared TypeDB client crate with connection pool, typed query builder with mandatory user-id injection, transaction helpers, and health check. Prerequisite for ALL other KG blocks." \
  "0" \
  "kg,block-1,foundation" \
  "specs/kg-implementation/block-1-typedb-client.md"

create_bead "block-2" \
  "Schema Deployment CLI" \
  "CLI tool to apply veracity-schema.tql and veracity-functions.tql to TypeDB, track migration versions, validate schema consistency. See docs/design/schema-migration.md." \
  "1" \
  "kg,block-2,tooling" \
  "specs/kg-implementation/block-2-schema-cli.md"

create_bead "block-3" \
  "CDC Pipeline (PG → Redis → TypeDB)" \
  "CDC worker: PG staging table, Redis Streams consumer, transformer mapping PG rows to TypeDB inserts, DLQ in PG. Biggest implementation block. See docs/design/cdc-pipeline.md." \
  "0" \
  "kg,block-3,pipeline" \
  "specs/kg-implementation/block-3-cdc-pipeline.md"

create_bead "block-4" \
  "Query Router (PG vs TypeDB)" \
  "Route handler middleware directing queries to PG or TypeDB based on type. 4 categories: Pure PG, TypeDB simple, TypeDB inference, Combined. Graceful degradation. See docs/design/query-router.md." \
  "1" \
  "kg,block-4,api" \
  "specs/kg-implementation/block-4-query-router.md"

create_bead "block-5" \
  "Extraction Pipeline Enhancement" \
  "Upgrade core extraction (ExtractedFact) to produce TypeDB-ready entity/relation structures. Wire into CDC staging. See docs/design/extraction-pipeline.md." \
  "1" \
  "kg,block-5,extraction" \
  "specs/kg-implementation/block-5-extraction.md"

create_bead "block-6" \
  "Research Graph Write API" \
  "Direct TypeDB write endpoints for theories, reasoning steps, annotations, question decomposition. Bypasses CDC for immediate consistency. See docs/design/query-router.md §Research Graph Write API." \
  "1" \
  "kg,block-6,api" \
  "specs/kg-implementation/block-6-research-api.md"

create_bead "block-7" \
  "Frontend KG Integration" \
  "Wire graph data into Svelte UI — workspace evidence views, theory management, evidence lifecycle display, graph visualization." \
  "2" \
  "kg,block-7,frontend" \
  "specs/kg-implementation/block-7-frontend.md"

# ── Set up dependencies ──
if ! $DRY_RUN; then
  log "Setting up dependencies..."

  # Block 2, 3, 4 all depend on Block 1
  for dep_key in block-2 block-3 block-4; do
    if [[ -n "${BEAD_IDS[$dep_key]:-}" && -n "${BEAD_IDS[block-1]:-}" ]]; then
      bd dep add "${BEAD_IDS[$dep_key]}" "${BEAD_IDS[block-1]}" 2>/dev/null || true
      log "  ${BEAD_IDS[$dep_key]} depends on ${BEAD_IDS[block-1]} (block-1)"
    fi
  done

  # Block 5 depends on Block 1 and Block 3
  if [[ -n "${BEAD_IDS[block-5]:-}" ]]; then
    bd dep add "${BEAD_IDS[block-5]}" "${BEAD_IDS[block-1]}" 2>/dev/null || true
    bd dep add "${BEAD_IDS[block-5]}" "${BEAD_IDS[block-3]}" 2>/dev/null || true
    log "  ${BEAD_IDS[block-5]} depends on block-1, block-3"
  fi

  # Block 6 depends on Block 1 and Block 4
  if [[ -n "${BEAD_IDS[block-6]:-}" ]]; then
    bd dep add "${BEAD_IDS[block-6]}" "${BEAD_IDS[block-1]}" 2>/dev/null || true
    bd dep add "${BEAD_IDS[block-6]}" "${BEAD_IDS[block-4]}" 2>/dev/null || true
    log "  ${BEAD_IDS[block-6]} depends on block-1, block-4"
  fi

  # Block 7 depends on Block 4 and Block 6
  if [[ -n "${BEAD_IDS[block-7]:-}" ]]; then
    bd dep add "${BEAD_IDS[block-7]}" "${BEAD_IDS[block-4]}" 2>/dev/null || true
    bd dep add "${BEAD_IDS[block-7]}" "${BEAD_IDS[block-6]}" 2>/dev/null || true
    log "  ${BEAD_IDS[block-7]} depends on block-4, block-6"
  fi
fi

log ""
log "Setup complete!"
log ""
log "Created beads:"
for key in block-1 block-2 block-3 block-4 block-5 block-6 block-7; do
  log "  $key → ${BEAD_IDS[$key]:-'(not created)'}"
done
log ""
log "Dependency graph:"
log "  block-1 (TypeDB Client) ← no deps"
log "  block-2 (Schema CLI)    ← block-1"
log "  block-3 (CDC Pipeline)  ← block-1"
log "  block-4 (Query Router)  ← block-1"
log "  block-5 (Extraction)    ← block-1, block-3"
log "  block-6 (Research API)  ← block-1, block-4"
log "  block-7 (Frontend)      ← block-4, block-6"
log ""
log "Next steps:"
log "  1. Write spec files in specs/kg-implementation/"
log "  2. Run: ./scripts/swarm/orchestrator.sh"
