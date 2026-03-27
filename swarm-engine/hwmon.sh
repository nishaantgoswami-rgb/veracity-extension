#!/usr/bin/env bash
# ============================================================
# Hardware Pressure Monitor
# ============================================================
#
# Monitors CPU, memory, and disk usage. Provides a pressure state
# (NORMAL / PRESSURE / CRITICAL) and caps effective lanes accordingly.
#
# Sourced by engine.sh. Requires: /proc/meminfo, /proc/loadavg, df
#
# ============================================================

# ── Thresholds (overridable via project config / env) ──

# Memory: percentage used
HWMON_MEM_PRESSURE_PCT="${HWMON_MEM_PRESSURE_PCT:-80}"     # NORMAL → PRESSURE
HWMON_MEM_CRITICAL_PCT="${HWMON_MEM_CRITICAL_PCT:-92}"     # PRESSURE → CRITICAL

# CPU: load average relative to nproc (ratio, e.g., 0.85 = 85% of cores)
HWMON_CPU_PRESSURE_RATIO="${HWMON_CPU_PRESSURE_RATIO:-85}" # percent of nproc (NORMAL → PRESSURE)
HWMON_CPU_CRITICAL_RATIO="${HWMON_CPU_CRITICAL_RATIO:-95}" # percent of nproc (PRESSURE → CRITICAL)

# Disk: percentage used on PROJECT_DIR filesystem
HWMON_DISK_PRESSURE_PCT="${HWMON_DISK_PRESSURE_PCT:-85}"   # NORMAL → PRESSURE
HWMON_DISK_CRITICAL_PCT="${HWMON_DISK_CRITICAL_PCT:-95}"   # PRESSURE → CRITICAL

# Lane caps per state
HWMON_PRESSURE_MAX_LANES="${HWMON_PRESSURE_MAX_LANES:-2}"  # Max lanes in PRESSURE state
HWMON_CRITICAL_MAX_LANES="${HWMON_CRITICAL_MAX_LANES:-0}"  # Max lanes in CRITICAL (0 = pause spawning)

# Sampling interval (seconds) — don't check hardware every poll cycle
HWMON_SAMPLE_INTERVAL="${HWMON_SAMPLE_INTERVAL:-15}"

# ── State ──
HWMON_STATE="NORMAL"                  # NORMAL | PRESSURE | CRITICAL
HWMON_LAST_SAMPLE=0                   # epoch of last sample
HWMON_LAST_MEM_PCT=0
HWMON_LAST_CPU_RATIO=0
HWMON_LAST_DISK_PCT=0
HWMON_NPROC=1

# Detect core count once at source time
HWMON_NPROC=$(nproc 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)

# ── Sampling functions ──

# Returns memory usage percentage (0-100)
_hwmon_mem_pct() {
  if [[ -f /proc/meminfo ]]; then
    awk '/^MemTotal:/{total=$2} /^MemAvailable:/{avail=$2} END{if(total>0) printf "%d", ((total-avail)*100/total); else print 0}' /proc/meminfo
  elif command -v vm_stat &>/dev/null; then
    # macOS fallback
    local pages_free pages_active pages_speculative pages_wired page_size total
    page_size=$(sysctl -n hw.pagesize 2>/dev/null || echo 4096)
    total=$(sysctl -n hw.memsize 2>/dev/null || echo 1)
    pages_free=$(vm_stat | awk '/Pages free:/{gsub(/\./,"",$3); print $3}')
    pages_speculative=$(vm_stat | awk '/Pages speculative:/{gsub(/\./,"",$3); print $3}')
    local avail=$(( (pages_free + pages_speculative) * page_size ))
    echo $(( (total - avail) * 100 / total ))
  else
    echo 0
  fi
}

# Returns CPU load as percentage of nproc (0-100+)
# Uses 1-minute load average
_hwmon_cpu_ratio() {
  local load1
  if [[ -f /proc/loadavg ]]; then
    load1=$(awk '{print $1}' /proc/loadavg)
  elif command -v sysctl &>/dev/null; then
    load1=$(sysctl -n vm.loadavg 2>/dev/null | awk '{print $2}')
  else
    echo 0
    return
  fi
  # Convert to percentage of nproc: (load / nproc) * 100
  # Use awk for float math
  awk -v loadavg="$load1" -v nproc="$HWMON_NPROC" 'BEGIN{printf "%d", (loadavg/nproc)*100}'
}

# Returns disk usage percentage for PROJECT_DIR filesystem
_hwmon_disk_pct() {
  local target="${PROJECT_DIR:-.}"
  df -P "$target" 2>/dev/null | awk 'NR==2{gsub(/%/,"",$5); print $5}'
}

# ── Core: sample and update state ──

# Sample hardware metrics. Called from main loop.
# Only actually samples if HWMON_SAMPLE_INTERVAL has elapsed.
_hwmon_sample() {
  local now
  now=$(date +%s)
  if [[ $((now - HWMON_LAST_SAMPLE)) -lt $HWMON_SAMPLE_INTERVAL ]]; then
    return
  fi
  HWMON_LAST_SAMPLE=$now

  HWMON_LAST_MEM_PCT=$(_hwmon_mem_pct)
  HWMON_LAST_CPU_RATIO=$(_hwmon_cpu_ratio)
  HWMON_LAST_DISK_PCT=$(_hwmon_disk_pct)

  # Sanitize (default to 0 if sampling failed)
  HWMON_LAST_MEM_PCT=${HWMON_LAST_MEM_PCT:-0}
  HWMON_LAST_CPU_RATIO=${HWMON_LAST_CPU_RATIO:-0}
  HWMON_LAST_DISK_PCT=${HWMON_LAST_DISK_PCT:-0}

  _hwmon_update_state
}

# Update pressure state based on latest sample.
_hwmon_update_state() {
  local prev_state="$HWMON_STATE"
  local new_state="NORMAL"

  # Any metric hitting CRITICAL threshold → CRITICAL
  if [[ $HWMON_LAST_MEM_PCT -ge $HWMON_MEM_CRITICAL_PCT ]] || \
     [[ $HWMON_LAST_CPU_RATIO -ge $HWMON_CPU_CRITICAL_RATIO ]] || \
     [[ $HWMON_LAST_DISK_PCT -ge $HWMON_DISK_CRITICAL_PCT ]]; then
    new_state="CRITICAL"
  # Any metric hitting PRESSURE threshold → PRESSURE
  elif [[ $HWMON_LAST_MEM_PCT -ge $HWMON_MEM_PRESSURE_PCT ]] || \
       [[ $HWMON_LAST_CPU_RATIO -ge $HWMON_CPU_PRESSURE_RATIO ]] || \
       [[ $HWMON_LAST_DISK_PCT -ge $HWMON_DISK_PRESSURE_PCT ]]; then
    new_state="PRESSURE"
  fi

  # Hysteresis: require NORMAL readings to step DOWN from CRITICAL → PRESSURE → NORMAL
  # (prevents flapping at threshold boundaries)
  case "$HWMON_STATE" in
    CRITICAL)
      if [[ "$new_state" == "NORMAL" ]]; then
        new_state="PRESSURE"  # step down through PRESSURE first
      fi
      ;;
    PRESSURE)
      # Allow direct transition to CRITICAL, or down to NORMAL
      ;;
  esac

  HWMON_STATE="$new_state"

  if [[ "$HWMON_STATE" != "$prev_state" ]]; then
    local reason=""
    [[ $HWMON_LAST_MEM_PCT -ge $HWMON_MEM_PRESSURE_PCT ]] && reason="mem=${HWMON_LAST_MEM_PCT}%"
    [[ $HWMON_LAST_CPU_RATIO -ge $HWMON_CPU_PRESSURE_RATIO ]] && reason="${reason:+$reason, }cpu=${HWMON_LAST_CPU_RATIO}%"
    [[ $HWMON_LAST_DISK_PCT -ge $HWMON_DISK_PRESSURE_PCT ]] && reason="${reason:+$reason, }disk=${HWMON_LAST_DISK_PCT}%"
    [[ -z "$reason" ]] && reason="all metrics normal"

    if declare -f log >/dev/null 2>&1; then
      log "  Hardware: $prev_state → $HWMON_STATE ($reason)"
    fi

    # Emit event on state transition
    if declare -f _emit_event >/dev/null 2>&1; then
      _emit_event "${EVT_HW_PRESSURE:-hw.pressure}" \
        prev_state="$prev_state" new_state="$HWMON_STATE" \
        mem_pct="$HWMON_LAST_MEM_PCT" cpu_ratio="$HWMON_LAST_CPU_RATIO" \
        disk_pct="$HWMON_LAST_DISK_PCT" || true
    fi
  fi
}

# Returns the max lanes allowed by hardware pressure state.
# The engine should use min(provider_lanes, hw_lanes) as effective max.
_hwmon_max_lanes() {
  case "$HWMON_STATE" in
    NORMAL)   echo "$SWARM_MAX_LANES" ;;
    PRESSURE) echo "$HWMON_PRESSURE_MAX_LANES" ;;
    CRITICAL) echo "$HWMON_CRITICAL_MAX_LANES" ;;
  esac
}

# Returns a one-line summary for metrics logging.
_hwmon_summary() {
  echo "hw=$HWMON_STATE mem=${HWMON_LAST_MEM_PCT}% cpu=${HWMON_LAST_CPU_RATIO}%/${HWMON_NPROC}cores disk=${HWMON_LAST_DISK_PCT}%"
}
