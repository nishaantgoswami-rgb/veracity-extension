<script lang="ts">
  import { workspaceStore } from '../../stores/workspaces.svelte';
  import { streamResearch, type ClaimVerdict, type ResearchSource, type ResearchEvidence } from '../../api/research';
  import type { Workspace, Claim, Evidence, Source, Connection, ClaimVerdict as ClaimVerdictType } from '../../types/workspace';
  import { inquiryStore } from '../../stores/inquiries.svelte';

  // ── Props ──
  interface Props {
    workspaceId: string;
  }

  let { workspaceId }: Props = $props();

  // ── State ──
  let workspace = $derived(workspaceStore.get(workspaceId));
  let claims = $derived(workspace?.knowledgeGraph.claims ?? []);
  let sources = $derived(workspace?.knowledgeGraph.sources ?? []);
  let connections = $derived(workspace?.knowledgeGraph.connections ?? []);
  let workingModel = $derived(workspace?.workingModel);

  let query = $state('');
  let isResearching = $state(false);
  let searchStatus = $state('');

  // Expanded claim state
  let expandedClaims = $state<Set<string>>(new Set());

  // ── Handlers ──

  function toggleClaim(claimId: string) {
    const newSet = new Set(expandedClaims);
    if (newSet.has(claimId)) {
      newSet.delete(claimId);
    } else {
      newSet.add(claimId);
    }
    expandedClaims = newSet;
  }

  async function handleSubmit() {
    if (!query.trim() || isResearching || !workspaceId) return;

    isResearching = true;
    searchStatus = 'Starting research...';

    // Add query to inquiry store (for history)
    const inquiryId = inquiryStore.createInquiry();
    inquiryStore.addMessage(inquiryId, {
      kind: 'query',
      id: 'q_' + Date.now(),
      query: query.trim(),
      ts: Date.now(),
    });

    // Link inquiry to workspace
    workspaceStore.addInquiry(workspaceId, inquiryId);

    const existingClaims = workspace?.knowledgeGraph.claims ?? [];

    const { abort, done } = streamResearch(
      {
        query: query.trim(),
        workspaceId,
        existingClaims,
      },
      {
        onStart(researchId) {
          searchStatus = 'Research started: ' + researchId;
        },
        onQueryClassified(type, context) {
          searchStatus = `Query classified as ${type}`;
        },
        onClaimsIdentified(claimed) {
          searchStatus = `Identified ${claimed.length} claims`;
        },
        onEvidenceFound(data) {
          searchStatus = `Found evidence for: ${data.claim_text.slice(0, 50)}...`;
        },
        onCrossReference(conns) {
          searchStatus = `Cross-referenced with ${conns.length} existing claims`;
        },
        onVerdicts(verdicts) {
          searchStatus = `Produced ${verdicts.length} verdicts`;
        },
        onComplete(data) {
          isResearching = false;
          searchStatus = 'Research complete';

          // Update workspace knowledge graph
          workspaceStore.updateKnowledgeGraph(workspaceId, {
            claims: data.claims,
            evidence: data.evidence,
            sources: data.sources,
            connections: data.connections,
          });

          // Update working model
          const avgConfidence = data.claims.reduce((sum, c) => sum + c.confidence, 0) / data.claims.length;
          const confirmedCount = data.claims.filter(c => c.verdict === 'confirmed').length;
          const refutedCount = data.claims.filter(c => c.verdict === 'refuted').length;
          const contestedCount = data.claims.filter(c => c.verdict === 'contested').length;

          let stability: 'shifting' | 'stabilizing' | 'stable' = 'shifting';
          if (confirmedCount + refutedCount >= data.claims.length * 0.7) {
            stability = 'stable';
          } else if (confirmedCount + refutedCount > 0) {
            stability = 'stabilizing';
          }

          // Extract gaps from unverifiable/pending claims
          const gaps = data.claims
            .filter(c => c.verdict === 'unverifiable' || c.verdict === 'pending')
            .map(c => c.text);

          workspaceStore.updateWorkingModel(workspaceId, {
            confidence: avgConfidence,
            stability,
            gaps,
          });

          query = '';
        },
        onError(message) {
          isResearching = false;
          searchStatus = 'Error: ' + message;
          inquiryStore.addMessage(inquiryId, {
            kind: 'error',
            id: 'err_' + Date.now(),
            message,
            ts: Date.now(),
          });
        },
      }
    );

    await done;
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSubmit();
    }
  }

  // ── Helpers ──

  function getVerdictColor(verdict: string): string {
    switch (verdict) {
      case 'confirmed':
        return 'var(--accent-success)';
      case 'refuted':
        return 'var(--accent-danger)';
      case 'contested':
        return 'var(--accent-warning)';
      case 'unverifiable':
        return 'var(--text-muted)';
      case 'pending':
        return 'var(--accent-primary)';
      default:
        return 'var(--text-muted)';
    }
  }

  function getVerdictLabel(verdict: string): string {
    return verdict.charAt(0).toUpperCase() + verdict.slice(1);
  }

  function getEvidenceForClaim(claimId: string): Evidence[] {
    return workspace?.knowledgeGraph.evidence.filter(e => e.supports.includes(claimId)) ?? [];
  }

  function getEvidenceAgainstClaim(claimId: string): Evidence[] {
    return workspace?.knowledgeGraph.evidence.filter(e => e.refutes.includes(claimId)) ?? [];
  }

  function getSourceForEvidence(evidence: Evidence): Source | undefined {
    return sources.find(s => s.id === evidence.sourceId);
  }

  function getStabilityLabel(stability: string): string {
    switch (stability) {
      case 'stable':
        return 'Stable';
      case 'stabilizing':
        return 'Stabilizing';
      case 'shifting':
        return 'Shifting';
      default:
        return stability;
    }
  }
</script>

<div class="rwv">
  <!-- Header -->
  <div class="rwv-header">
    <h1 class="rwv-title">{workspace?.title || 'Research Workspace'}</h1>
    <div class="rwv-focus">{workspace?.focus || ''}</div>
  </div>

  <!-- Working Model Summary -->
  {#if workingModel}
    <div class="rwv-model">
      <div class="rwv-model-header">Working Model</div>
      <div class="rwv-model-stats">
        <div class="rwv-stat">
          <span class="rwv-stat-label">Confidence</span>
          <span class="rwv-stat-value">{Math.round(workingModel.confidence * 100)}%</span>
        </div>
        <div class="rwv-stat">
          <span class="rwv-stat-label">Stability</span>
          <span class="rwv-stat-value">{getStabilityLabel(workingModel.stability)}</span>
        </div>
      </div>
      {#if workingModel.gaps.length > 0}
        <div class="rwv-gaps">
          <span class="rwv-gaps-label">Gaps:</span>
          {#each workingModel.gaps as gap}
            <span class="rwv-gap">{gap.slice(0, 40)}{gap.length > 40 ? '...' : ''}</span>
          {/each}
        </div>
      {/if}
    </div>
  {/if}

  <!-- Main content -->
  <div class="rwv-content">
    <!-- Claims section -->
    <div class="rwv-section">
      <h2 class="rwv-section-title">Claims ({claims.length})</h2>
      {#if claims.length === 0}
        <div class="rwv-empty">No claims yet. Ask a question below.</div>
      {:else}
        <div class="rwv-claims">
          {#each claims as claim}
            <div class="rwv-claim" class:expanded={expandedClaims.has(claim.id)}>
              <button class="rwv-claim-header" onclick={() => toggleClaim(claim.id)}>
                <span class="rwv-claim-text">{claim.text}</span>
                <span
                  class="rwv-claim-badge"
                  style="background: {getVerdictColor(claim.verdict)}20; color: {getVerdictColor(claim.verdict)}"
                >
                  {getVerdictLabel(claim.verdict)}
                </span>
              </button>
              {#if expandedClaims.has(claim.id)}
                <div class="rwv-claim-detail">
                  <div class="rwv-evidence-counts">
                    <span class="rwv-evidence-for">
                      {getEvidenceForClaim(claim.id).length} for
                    </span>
                    <span class="rwv-evidence-against">
                      {getEvidenceAgainstClaim(claim.id).length} against
                    </span>
                  </div>
                  {#if claim.verdict !== 'pending'}
                    <div class="rwv-claim-summary">
                      Confidence: {Math.round(claim.confidence * 100)}%
                    </div>
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Sources section -->
    <div class="rwv-section">
      <h2 class="rwv-section-title">Sources ({sources.length})</h2>
      {#if sources.length === 0}
        <div class="rwv-empty">No sources yet.</div>
      {:else}
        <div class="rwv-sources">
          {#each sources as source}
            <a href={source.url} target="_blank" rel="noopener" class="rwv-source">
              <span class="rwv-source-domain">{source.domain}</span>
              <span class="rwv-source-reliability">
                {Math.round(source.reliability * 100)}%
              </span>
            </a>
          {/each}
        </div>
      {/if}
    </div>
  </div>

  <!-- Input bar -->
  <div class="rwv-input">
    <div class="rwv-input-wrap">
      <textarea
        bind:value={query}
        onkeydown={handleKeydown}
        placeholder="Ask a question in this workspace..."
        rows="1"
        disabled={isResearching}
      ></textarea>
      <button
        class="rwv-submit"
        onclick={handleSubmit}
        disabled={isResearching || !query.trim()}
      >
        {#if isResearching}
          <span class="rwv-spinner"></span>
        {:else}
          <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5">
            <line x1="5" y1="12" x2="19" y2="12"/>
            <polyline points="12 5 19 12 12 19"/>
          </svg>
        {/if}
      </button>
    </div>
    {#if searchStatus}
      <div class="rwv-status">{searchStatus}</div>
    {/if}
  </div>
</div>

<style>
  .rwv {
    display: flex;
    flex-direction: column;
    height: 100%;
    overflow: hidden;
    background: var(--bg-primary);
  }

  /* Header */
  .rwv-header {
    padding: 16px 24px;
    border-bottom: 1px solid var(--glass-border);
  }

  .rwv-title {
    margin: 0;
    font-size: 1.25rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .rwv-focus {
    margin-top: 4px;
    font-size: 0.875rem;
    color: var(--text-muted);
  }

  /* Working Model */
  .rwv-model {
    padding: 12px 24px;
    background: var(--bg-secondary);
    border-bottom: 1px solid var(--glass-border);
  }

  .rwv-model-header {
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-tertiary);
    margin-bottom: 8px;
  }

  .rwv-model-stats {
    display: flex;
    gap: 24px;
  }

  .rwv-stat {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rwv-stat-label {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .rwv-stat-value {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
  }

  .rwv-gaps {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    margin-top: 10px;
    align-items: center;
  }

  .rwv-gaps-label {
    font-size: 0.7rem;
    color: var(--text-muted);
  }

  .rwv-gap {
    padding: 3px 8px;
    background: var(--bg-hover);
    border-radius: 4px;
    font-size: 0.75rem;
    color: var(--text-secondary);
  }

  /* Content */
  .rwv-content {
    flex: 1;
    overflow-y: auto;
    padding: 16px 24px;
  }

  .rwv-section {
    margin-bottom: 24px;
  }

  .rwv-section-title {
    margin: 0 0 12px;
    font-size: 0.85rem;
    font-weight: 600;
    color: var(--text-secondary);
  }

  .rwv-empty {
    padding: 16px;
    text-align: center;
    color: var(--text-muted);
    font-size: 0.875rem;
    background: var(--bg-secondary);
    border-radius: 8px;
  }

  /* Claims */
  .rwv-claims {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .rwv-claim {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    overflow: hidden;
    transition: border-color 0.15s;
  }

  .rwv-claim:hover {
    border-color: var(--glass-border-hover);
  }

  .rwv-claim-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    padding: 12px 16px;
    border: none;
    background: transparent;
    cursor: pointer;
    text-align: left;
  }

  .rwv-claim-text {
    flex: 1;
    font-size: 0.875rem;
    color: var(--text-primary);
    line-height: 1.4;
  }

  .rwv-claim-badge {
    padding: 3px 10px;
    border-radius: 4px;
    font-size: 0.7rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    flex-shrink: 0;
  }

  .rwv-claim-detail {
    padding: 12px 16px;
    border-top: 1px solid var(--glass-border);
    background: var(--bg-primary);
  }

  .rwv-evidence-counts {
    display: flex;
    gap: 16px;
    font-size: 0.8rem;
  }

  .rwv-evidence-for {
    color: var(--accent-success);
  }

  .rwv-evidence-against {
    color: var(--accent-danger);
  }

  .rwv-claim-summary {
    margin-top: 8px;
    font-size: 0.8rem;
    color: var(--text-muted);
  }

  /* Sources */
  .rwv-sources {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
  }

  .rwv-source {
    display: inline-flex;
    align-items: center;
    gap: 8px;
    padding: 6px 12px;
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 6px;
    text-decoration: none;
    transition: all 0.15s;
  }

  .rwv-source:hover {
    border-color: var(--accent-primary);
  }

  .rwv-source-domain {
    font-size: 0.8rem;
    color: var(--text-secondary);
  }

  .rwv-source-reliability {
    font-size: 0.7rem;
    font-weight: 600;
    color: var(--accent-success);
  }

  /* Input */
  .rwv-input {
    padding: 16px 24px;
    border-top: 1px solid var(--glass-border);
    background: var(--bg-secondary);
  }

  .rwv-input-wrap {
    display: flex;
    align-items: flex-end;
    gap: 8px;
    background: var(--bg-primary);
    border: 1px solid var(--glass-border);
    border-radius: 10px;
    padding: 4px 6px 4px 0;
  }

  .rwv-input-wrap:focus-within {
    border-color: var(--glass-border-hover);
  }

  .rwv-input-wrap textarea {
    flex: 1;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 0.875rem;
    line-height: 1.5;
    resize: none;
    outline: none;
    padding: 10px 14px;
    font-family: inherit;
    min-height: unset;
  }

  .rwv-input-wrap textarea::placeholder {
    color: var(--text-muted);
  }

  .rwv-submit {
    width: 36px;
    height: 36px;
    border: none;
    border-radius: 8px;
    background: var(--accent-primary);
    color: var(--bg-primary);
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    transition: opacity 0.15s, background 0.15s;
    padding: 0;
  }

  .rwv-submit:hover:not(:disabled) {
    background: var(--accent-primary-hover);
  }

  .rwv-submit:disabled {
    opacity: 0.35;
    cursor: not-allowed;
  }

  .rwv-status {
    margin-top: 8px;
    font-size: 0.75rem;
    color: var(--text-muted);
  }

  .rwv-spinner {
    width: 16px;
    height: 16px;
    border: 2px solid var(--bg-primary);
    border-top-color: transparent;
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
</style>
