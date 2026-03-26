#!/usr/bin/env bash
# ============================================================
# Event Type Constants
# ============================================================
#
# Shell constants for swarm engine event types.
# Source this file to use these constants instead of raw strings.
# Usage: source engine/events.sh
# ============================================================

# Spawn events — agent starts
EVT_SPAWN_IMPLEMENT="spawn.implement"
EVT_SPAWN_REVIEW="spawn.review"
EVT_SPAWN_QA="spawn.qa"
EVT_SPAWN_ESCALATION="spawn.escalation"

# Complete events — agent finishes
EVT_COMPLETE_IMPLEMENT="complete.implement"
EVT_COMPLETE_REVIEW="complete.review"
EVT_COMPLETE_QA="complete.qa"
EVT_COMPLETE_ESCALATION="complete.escalation"

# Escalation event
EVT_ESCALATION="escalation"

# Merge events
EVT_MERGE_START="merge.start"
EVT_MERGE_SUCCESS="merge.success"
EVT_MERGE_CONFLICT="merge.conflict"

# Bead lifecycle events
EVT_BEAD_PARK="bead.park"
EVT_BEAD_STALL="bead.stall"

# Cycle events
EVT_CYCLE_START="cycle.start"
EVT_CYCLE_COMPLETE="cycle.complete"

# Engine lifecycle events
EVT_ENGINE_START="engine.start"
EVT_ENGINE_STOP="engine.stop"

# Supervisor events
EVT_SUPERVISOR_DIAGNOSE="supervisor.diagnose"
EVT_SUPERVISOR_ACTION="supervisor.action"

# Error event
EVT_ERROR="error"
