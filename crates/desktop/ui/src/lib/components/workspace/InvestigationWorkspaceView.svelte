<script lang="ts">
  import { onMount, onDestroy } from 'svelte';
  import { 
    startEngine, 
    pauseEngine, 
    resumeEngine, 
    stopEngine, 
    streamEngine, 
    type EngineStreamCallbacks, 
    type ActivityItem,
    eventToActivity 
  } from '../../api/researcher-engine';
  import { showError } from '../../stores/notifications';
  import ActivityFeed from './ActivityFeed.svelte';
  
  // Types for workspace data
  interface WorkspaceClaim {
    id: string;
    text: string;
    confidence: number;
    evidence: Array<{ id: string; verdict: string }>;
  }
  
  interface WorkspaceSource {
    id: string;
    url: string;
    title: string;
  }
  
  interface Workspace {
    id: string;
    title: string;
    focus: string;
    type: 'research' | 'investigation';
    knowledgeGraph: {
      claims: WorkspaceClaim[];
      evidence: any[];
      sources: WorkspaceSource[];
      connections: any[];
    };
    workingModel: {
      summary: string;
      confidence: number;
      stability: string;
      gaps: string[];
    };
    engineStatus: 'active' | 'paused' | 'complete' | 'not_running';
  }

  interface Props {
    workspace: Workspace;
    onKnowledgeGraphUpdate?: (kg: Workspace['knowledgeGraph']) => void;
    onWorkingModelUpdate?: (wm: Workspace['workingModel']) => void;
    onEngineStatusChange?: (status: Workspace['engineStatus']) => void;
  }

  let { 
    workspace,
    onKnowledgeGraphUpdate,
    onWorkingModelUpdate,
    onEngineStatusChange
  }: Props = $props();

  // ── State ──
  let engineStatus = $state<Workspace['engineStatus']>('not_running');
  let cycleCount = $state(0);
  let nextCycleIn = $state(0);
  let activities: ActivityItem[] = $state([]);
  let confidence = $state(0);
  let stability = $state('shifting');
  let totalClaims = $state(0);
  let totalEvidence = $state(0);
  let totalSources = $state(0);

  let streamAbort: (() => void) | null = null;
  let pendingEngineAction: 'start' | 'pause' | 'resume' | 'stop' | null = $state(null);

  $effect(() => {
    engineStatus = workspace.engineStatus || 'not_running';
    confidence = workspace.workingModel?.confidence || 0;
    stability = workspace.workingModel?.stability || 'shifting';
    totalClaims = workspace.knowledgeGraph?.claims?.length || 0;
    totalEvidence = workspace.knowledgeGraph?.evidence?.length || 0;
    totalSources = workspace.knowledgeGraph?.sources?.length || 0;
  });

  // ── Engine callbacks ──
  const engineCallbacks: EngineStreamCallbacks = {
    onCycleStart(cycle: number) {
      cycleCount = cycle;
      activities = [...activities, eventToActivity('cycle_start', { cycle })];
    },
    onGapsIdentified(gaps: Array<{ type: string; claim_text: string; priority: number }>) {
      activities = [...activities, eventToActivity('gaps_identified', { 
        count: gaps.length, 
        gaps: gaps.map((gap) => ({ claim_text: gap.claim_text, priority: gap.priority })) 
      })];
    },
    onNoGapsFound(message: string) {
      activities = [...activities, eventToActivity('no_gaps_found', { message })];
    },
    onSearchesPlanned(count: number) {
      activities = [...activities, eventToActivity('searches_planned', { count })];
    },
    onEvidenceGathered(data: { evidence_count: number; source_count: number }) {
      activities = [...activities, eventToActivity('evidence_gathered', data)];
    },
    onEvaluationComplete(data: { claims_updated: number; new_connections: number }) {
      activities = [...activities, eventToActivity('evaluation_complete', data)];
    },
    onGraphUpdated(data: {
      total_claims: number;
      total_evidence: number;
      total_sources: number;
      working_model: { confidence?: number; stability?: string } | object;
    }) {
      totalClaims = data.total_claims;
      totalEvidence = data.total_evidence;
      totalSources = data.total_sources;
      
      if (data.working_model) {
        confidence = (data.working_model as any).confidence || confidence;
        stability = (data.working_model as any).stability || stability;
      }
      
      activities = [...activities, eventToActivity('graph_updated', data)];
      
      // Notify parent of updates
      onKnowledgeGraphUpdate?.({
        claims: workspace.knowledgeGraph.claims,
        evidence: workspace.knowledgeGraph.evidence,
        sources: workspace.knowledgeGraph.sources,
        connections: workspace.knowledgeGraph.connections,
      });
      onWorkingModelUpdate?.({
        summary: workspace.workingModel.summary,
        confidence,
        stability,
        gaps: workspace.workingModel.gaps,
      });
    },
    onCycleComplete(data: { cycle: number; next_cycle_in: number }) {
      nextCycleIn = data.next_cycle_in;
      activities = [...activities, eventToActivity('cycle_complete', data)];
    },
    onCycleError(data: { cycle: number; error: string }) {
      activities = [...activities, eventToActivity('cycle_error', data)];
    },
    onEnginePaused() {
      engineStatus = 'paused';
      activities = [...activities, eventToActivity('engine_paused', {})];
      onEngineStatusChange?.('paused');
    },
    onEngineResumed() {
      engineStatus = 'active';
      activities = [...activities, eventToActivity('engine_resumed', {})];
      onEngineStatusChange?.('active');
    },
    onEngineComplete() {
      engineStatus = 'complete';
      activities = [...activities, eventToActivity('engine_complete', {})];
      onEngineStatusChange?.('complete');
    },
    onError(message: string) {
      activities = [...activities, eventToActivity('error', { message })];
    },
  };

  // ── Lifecycle ──
  onMount(() => {
    // Start engine if workspace has investigation type
    if (workspace.type === 'investigation' && engineStatus === 'not_running') {
      startResearchEngine();
    }
  });

  onDestroy(() => {
    if (streamAbort) {
      streamAbort();
    }
  });

  // ── Actions ──
  async function startResearchEngine() {
    if (pendingEngineAction) return;
    pendingEngineAction = 'start';
    try {
      await startEngine(
        workspace.id,
        workspace.knowledgeGraph,
        workspace.workingModel
      );
      engineStatus = 'active';
      onEngineStatusChange?.('active');
      
      // Start streaming events
      const stream = streamEngine(workspace.id, engineCallbacks);
      streamAbort = stream.abort;
      
      activities = [...activities, eventToActivity('cycle_start', { cycle: 1 })];
    } catch (err) {
      console.error('Failed to start researcher engine:', err);
      const message = err instanceof Error ? err.message : 'Failed to start engine';
      activities = [...activities, eventToActivity('error', { message })];
      showError(message);
    } finally {
      pendingEngineAction = null;
    }
  }

  async function handlePause() {
    if (pendingEngineAction) return;
    pendingEngineAction = 'pause';
    try {
      await pauseEngine(workspace.id);
      engineStatus = 'paused';
      onEngineStatusChange?.('paused');
    } catch (err) {
      console.error('Failed to pause engine:', err);
      showError(err instanceof Error ? err.message : 'Failed to pause engine');
    } finally {
      pendingEngineAction = null;
    }
  }

  async function handleResume() {
    if (pendingEngineAction) return;
    pendingEngineAction = 'resume';
    try {
      await resumeEngine(workspace.id);
      engineStatus = 'active';
      onEngineStatusChange?.('active');
    } catch (err) {
      console.error('Failed to resume engine:', err);
      showError(err instanceof Error ? err.message : 'Failed to resume engine');
    } finally {
      pendingEngineAction = null;
    }
  }

  async function handleStop() {
    if (pendingEngineAction) return;
    pendingEngineAction = 'stop';
    try {
      await stopEngine(workspace.id);
      engineStatus = 'complete';
      onEngineStatusChange?.('complete');
      activities = [...activities, eventToActivity('engine_complete', {})];
      if (streamAbort) {
        streamAbort();
        streamAbort = null;
      }
    } catch (err) {
      console.error('Failed to stop engine:', err);
      showError(err instanceof Error ? err.message : 'Failed to stop engine');
    } finally {
      pendingEngineAction = null;
    }
  }

  function formatNextCycle(seconds: number): string {
    const mins = Math.floor(seconds / 60);
    const secs = seconds % 60;
    return `${mins}:${secs.toString().padStart(2, '0')}`;
  }

  // ── Derived ──
  let statusColor = $derived(
    engineStatus === 'active' ? 'var(--accent-success)' :
    engineStatus === 'paused' ? 'var(--accent-warning)' :
    engineStatus === 'complete' ? 'var(--text-tertiary)' : 'var(--text-muted)'
  );
  
  let statusLabel = $derived(
    engineStatus === 'active' ? 'Active' :
    engineStatus === 'paused' ? 'Paused' :
    engineStatus === 'complete' ? 'Complete' : 'Not Running'
  );
</script>

<div class="investigation-workspace">
  <!-- Header -->
  <header class="workspace-header">
    <div class="header-left">
      <h1 class="workspace-title">Investigation: {workspace.title || workspace.focus}</h1>
    </div>
    <div class="header-right">
      <div class="engine-status" style="--status-color: {statusColor}">
        <span class="status-dot"></span>
        <span class="status-label">Engine: {statusLabel}</span>
      </div>
      {#if engineStatus === 'active'}
        <button class="control-btn pause" onclick={handlePause} title="Pause" disabled={pendingEngineAction !== null}>
          ⏸️ Pause
        </button>
        <button class="control-btn stop" onclick={handleStop} title="Stop" disabled={pendingEngineAction !== null}>
          ⏹️ Stop
        </button>
      {:else if engineStatus === 'paused'}
        <button class="control-btn resume" onclick={handleResume} title="Resume" disabled={pendingEngineAction !== null}>
          ▶️ Resume
        </button>
        <button class="control-btn stop" onclick={handleStop} title="Stop" disabled={pendingEngineAction !== null}>
          ⏹️ Stop
        </button>
      {/if}
    </div>
  </header>

  <!-- Working Model Summary -->
  <section class="working-model">
    <h2 class="section-title">Working Model</h2>
    <div class="model-stats">
      <div class="stat">
        <span class="stat-label">Confidence</span>
        <span class="stat-value">{Math.round(confidence * 100)}%</span>
      </div>
      <div class="stat">
        <span class="stat-label">Stability</span>
        <span class="stat-value">{stability}</span>
      </div>
      <div class="stat">
        <span class="stat-label">Cycle</span>
        <span class="stat-value">{cycleCount}</span>
      </div>
      {#if engineStatus === 'active' && nextCycleIn > 0}
        <div class="stat">
          <span class="stat-label">Next cycle in</span>
          <span class="stat-value">{formatNextCycle(nextCycleIn)}</span>
        </div>
      {/if}
    </div>
  </section>

  <!-- Main content -->
  <div class="workspace-content">
    <!-- Knowledge Graph / Organism visualization -->
    <section class="kg-visualization">
      <h2 class="section-title">Knowledge Graph</h2>
      <div class="kg-stats">
        <span class="kg-stat">Claims: {totalClaims}</span>
        <span class="kg-stat">Evidence: {totalEvidence}</span>
        <span class="kg-stat">Sources: {totalSources}</span>
      </div>
      <div class="organism-placeholder">
        <!-- This would render InvestigationOrganism in a full implementation -->
        <div class="placeholder-visual">
          <svg viewBox="0 0 400 300" class="kg-diagram">
            <!-- Simple visualization placeholder -->
            <circle cx="200" cy="150" r="40" fill="var(--accent-primary)" opacity="0.8" />
            <circle cx="140" cy="100" r="25" fill="var(--bg-tertiary)" stroke="var(--accent-primary)" stroke-width="2" />
            <circle cx="260" cy="100" r="25" fill="var(--bg-tertiary)" stroke="var(--accent-primary)" stroke-width="2" />
            <circle cx="140" cy="200" r="25" fill="var(--bg-tertiary)" stroke="var(--accent-primary)" stroke-width="2" />
            <circle cx="260" cy="200" r="25" fill="var(--bg-tertiary)" stroke="var(--accent-primary)" stroke-width="2" />
            <line x1="180" y1="120" x2="160" y2="90" stroke="var(--glass-border)" stroke-width="1" />
            <line x1="220" y1="120" x2="240" y2="90" stroke="var(--glass-border)" stroke-width="1" />
            <line x1="180" y1="180" x2="160" y2="200" stroke="var(--glass-border)" stroke-width="1" />
            <line x1="220" y1="180" x2="240" y2="200" stroke="var(--glass-border)" stroke-width="1" />
          </svg>
        </div>
      </div>
    </section>

    <!-- Activity Feed -->
    <section class="activity-section">
      <ActivityFeed {activities} />
    </section>
  </div>

  <!-- Claims list (expanded view like Research) -->
  <section class="claims-section">
    <h2 class="section-title">Claims</h2>
    <div class="claims-list">
      {#each workspace.knowledgeGraph.claims as claim (claim.id)}
        <div class="claim-card">
          <div class="claim-confidence" style="--confidence: {claim.confidence}">
            {Math.round(claim.confidence * 100)}%
          </div>
          <div class="claim-text">{claim.text}</div>
          <div class="claim-evidence">
            {claim.evidence.length} evidence items
          </div>
        </div>
      {:else}
        <p class="empty-claims">No claims yet. The researcher engine will identify claims as it gathers evidence.</p>
      {/each}
    </div>
  </section>
</div>

<style>
  .investigation-workspace {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
    background: var(--bg-primary);
    color: var(--text-primary);
  }

  .workspace-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px 24px;
    border-bottom: 1px solid var(--glass-border);
    background: var(--bg-secondary);
  }

  .header-left {
    display: flex;
    align-items: center;
    gap: 16px;
  }

  .workspace-title {
    font-size: 18px;
    font-weight: 600;
    margin: 0;
  }

  .header-right {
    display: flex;
    align-items: center;
    gap: 12px;
  }

  .engine-status {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    background: var(--bg-tertiary);
    border-radius: 16px;
    font-size: 13px;
  }

  .status-dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--status-color);
    animation: pulse 2s infinite;
  }

  @keyframes pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.5; }
  }

  .status-label {
    color: var(--text-secondary);
  }

  .control-btn {
    padding: 6px 12px;
    border: none;
    border-radius: 6px;
    font-size: 13px;
    cursor: pointer;
    transition: all 0.2s;
    background: var(--bg-tertiary);
    color: var(--text-primary);
  }

  .control-btn:hover {
    background: var(--glass-border);
  }

  .control-btn.pause {
    background: color-mix(in srgb, var(--accent-warning) 12.5%, transparent);
    color: var(--accent-warning);
  }

  .control-btn.stop {
    background: color-mix(in srgb, var(--accent-danger) 12.5%, transparent);
    color: var(--accent-danger);
  }

  .control-btn.resume {
    background: color-mix(in srgb, var(--accent-success) 12.5%, transparent);
    color: var(--accent-success);
  }

  .working-model {
    padding: 16px 24px;
    border-bottom: 1px solid var(--glass-border);
    background: var(--bg-secondary);
  }

  .section-title {
    font-size: 14px;
    font-weight: 600;
    color: var(--text-secondary);
    margin: 0 0 12px;
    text-transform: uppercase;
    letter-spacing: 0.5px;
  }

  .model-stats {
    display: flex;
    gap: 24px;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .stat-label {
    font-size: 11px;
    color: var(--text-muted);
    text-transform: uppercase;
  }

  .stat-value {
    font-size: 16px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .workspace-content {
    display: grid;
    grid-template-columns: 1fr 350px;
    gap: 16px;
    padding: 16px 24px;
    flex: 1;
    min-height: 0;
    overflow: hidden;
  }

  .kg-visualization {
    display: flex;
    flex-direction: column;
    background: var(--bg-secondary);
    border-radius: 8px;
    overflow: hidden;
  }

  .kg-stats {
    display: flex;
    gap: 16px;
    padding: 0 16px 12px;
    font-size: 12px;
    color: var(--text-muted);
  }

  .kg-stat {
    display: flex;
    align-items: center;
    gap: 4px;
  }

  .organism-placeholder {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--bg-tertiary);
    margin: 0 16px 16px;
    border-radius: 8px;
    overflow: hidden;
  }

  .placeholder-visual {
    width: 100%;
    height: 100%;
    max-height: 300px;
  }

  .kg-diagram {
    width: 100%;
    height: 100%;
  }

  .activity-section {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .claims-section {
    padding: 16px 24px;
    border-top: 1px solid var(--glass-border);
    max-height: 300px;
    overflow-y: auto;
  }

  .claims-list {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .claim-card {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 12px 16px;
    background: var(--bg-secondary);
    border-radius: 8px;
  }

  .claim-confidence {
    width: 48px;
    height: 48px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 50%;
    background: conic-gradient(
      var(--accent-primary) calc(var(--confidence) * 360deg),
      var(--bg-tertiary) 0
    );
    font-size: 12px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .claim-text {
    flex: 1;
    font-size: 14px;
  }

  .claim-evidence {
    font-size: 12px;
    color: var(--text-muted);
  }

  .empty-claims {
    padding: 24px;
    text-align: center;
    color: var(--text-muted);
    font-size: 14px;
  }
</style>
