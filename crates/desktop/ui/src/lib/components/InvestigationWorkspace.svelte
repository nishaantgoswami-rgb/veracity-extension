<script lang="ts">
  import { onMount } from 'svelte';
  import type { InvestigationDepth, InvestigationPhase } from '../types/investigation';
  import type { ActivityEntry } from '../types/inquiry';
  import { investigate } from '../api/investigation';
  import { streamInquiry } from '../api/inquiry';
  import { investigations } from '../stores/investigations';
  import { inquiryStore } from '../stores/inquiries.svelte';
  import { focusStore } from '../stores/focuses.svelte';
  import { transformResult } from '../utils/transformResult';
  import type { FocusType } from '../types/focus';
  import type { EscalationResult } from '../actions/escalate';
  import type { ProposedEntity, ProposedRelationship } from '../utils/extractEntities';

  import InquiryView from './investigation/InquiryView.svelte';
  import InquiryInput from './investigation/InquiryInput.svelte';
  import Sidebar from './investigation/Sidebar.svelte';
  import ResearchWorkspaceView from './workspace/ResearchWorkspaceView.svelte';
  import InvestigationFocusView from './focus/InvestigationFocusView.svelte';
  import SettingsModal from './SettingsModal.svelte';

  let {
    onSwitchView,
    initialEntityId = null,
    initialEntityType = null,
    onNavigate,
  }: {
    onSwitchView?: (view: string) => void;
    initialEntityId?: string | null;
    initialEntityType?: 'inquiry' | 'research' | 'investigation' | null;
    onNavigate?: (type: 'inquiry' | 'research' | 'investigation', id: string | null) => void;
  } = $props();

  // ── State ──
  let selectedId: string | null = $state(null);
  let selectedType: 'inquiry' | 'research' | 'investigation' = $state('inquiry');
  let routeApplied = false;
  let activitySeq = 0;
  let currentDepth: InvestigationDepth = $state('quick_check'); // Default to inquiry fast path

  // Track abort functions per inquiry (for concurrent investigations)
  let activeAborts: Map<string, () => void> = $state(new Map());

  // Search and settings state
  let searchQuery = $state('');
  let showSearch = $state(false);
  let showSettings = $state(false);

  // Pending entity proposals from escalation (passed to ResearchWorkspaceView)
  let pendingProposedEntities: ProposedEntity[] = $state([]);
  let pendingProposedRelationships: ProposedRelationship[] = $state([]);

  // ── Derived ──
  let inquiries = $derived(inquiryStore.inquiries);
  let activeInquiry = $derived(selectedType === 'inquiry' && selectedId ? inquiries.find(t => t.id === selectedId) ?? null : null);
  let isRunning = $derived(activeInquiry?.activeInvestigationId != null);
  let queueLength = $derived(activeInquiry?.queue.length ?? 0);

  // ── Init: load from server and select first inquiry ──
  let initialized = false;
  onMount(async () => {
    // Wait for auth init to complete before loading — otherwise we race
    // with token refresh and send expired tokens to the API.
    const { auth: authStore } = await import('../stores/auth');
    const { get } = await import('svelte/store');
    if (get(authStore).isLoading) {
      await new Promise<void>(resolve => {
        const unsub = authStore.subscribe(s => {
          if (!s.isLoading) { unsub(); resolve(); }
        });
      });
    }

    if (!inquiryStore._loaded) {
      await inquiryStore.loadFromServer();
    }
    if (!focusStore._loaded) {
      await focusStore.loadFromServer();
    }

    // Apply route from URL if provided (e.g. /inquiry/inq_123)
    if (initialEntityId && initialEntityType && !routeApplied) {
      routeApplied = true;
      selectedType = initialEntityType;
      // Find the entity in loaded data
      if (initialEntityType === 'inquiry') {
        const found = inquiryStore.inquiries.find(i => i.id === initialEntityId);
        if (found) selectedId = found.id;
      } else if (initialEntityType === 'research' || initialEntityType === 'investigation') {
        const found = focusStore.focuses.find(f => f.id === initialEntityId);
        if (found) {
          selectedId = found.id;
          selectedType = found.type === 'investigation' ? 'investigation' : 'research';
        }
      }
    }

    // Default: select the most recent inquiry with messages, or stay null (blank slate)
    if (selectedId === null && selectedType === 'inquiry') {
      const withMessages = inquiryStore.inquiries.find(i => i.messages.length > 0);
      if (withMessages) {
        selectedId = withMessages.id;
        // Push auto-selected inquiry to URL so refresh preserves state
        if (isPersisted(withMessages.id)) {
          onNavigate?.('inquiry', withMessages.id);
        }
      }
    }
    initialized = true;
  });

  // React to route changes from browser back/forward (App passes updated props)
  $effect(() => {
    if (!initialized) return;
    const eid = initialEntityId;
    const etype = initialEntityType;
    if (eid && etype) {
      if (eid !== selectedId) {
        selectedType = etype;
        if (etype === 'inquiry') {
          const found = inquiryStore.inquiries.find(i => i.id === eid);
          if (found) selectedId = found.id;
        } else {
          const found = focusStore.focuses.find(f => f.id === eid);
          if (found) selectedId = found.id;
        }
      }
    } else if (eid === null && initialEntityType === null) {
      // Navigated to "/" — clear selection
      selectedId = null;
      selectedType = 'inquiry';
    }
  });

  // ── Tool → human-readable translation ──
  function hostname(url: string): string {
    try { return new URL(url).hostname.replace(/^www\./, ''); } catch { return url; }
  }

  const PHASE_MESSAGES: Record<string, string> = {
    understanding: 'Classifying query...',
    planning: 'Planning lines of inquiry...',
    gathering: 'Gathering evidence...',
    analysis: 'Analyzing findings...',
    synthesis: 'Synthesizing report...',
    critique: 'Quality check...',
    decompose: 'Building working model...',
    investigating: 'Investigating...',
    synthesizing: 'Synthesizing findings...',
  };

  function makeActivity(kind: ActivityEntry['kind'], message: string, detail?: string): ActivityEntry {
    return { id: activitySeq++, kind, message, detail, ts: Date.now() };
  }

  function toolToActivity(tool: string, input: Record<string, unknown>): ActivityEntry {
    switch (tool) {
      case 'search_web':
        return makeActivity('search', `Searching for "${input.query}"`);
      case 'scrape_url':
        return makeActivity('read', `Reading ${hostname(input.url as string)}`, input.url as string);
      case 'extract_claims':
        return makeActivity('extract', input.source_url
          ? `Extracting claims from ${hostname(input.source_url as string)}`
          : 'Identifying assertions');
      case 'add_to_knowledge':
        return makeActivity('graph', input.source_url
          ? `Storing findings from ${hostname(input.source_url as string)}`
          : 'Building knowledge graph');
      case 'search_knowledge':
        return makeActivity('crossref', `Cross-referencing: "${input.query}"`);
      case 'delegate':
        return makeActivity('delegate', `Delegating lead: ${(input.question as string)?.slice(0, 80)}...`);
      default:
        return makeActivity('thinking', 'Processing...');
    }
  }

  // ── Core: run an investigation in an inquiry ──
  async function runInvestigation(inquiryId: string, query: string, depth: InvestigationDepth, skipQuery = false) {
    // 1. Append query message (unless retrying — query already shown)
    if (!skipQuery) {
      inquiryStore.addMessage(inquiryId, {
        kind: 'query',
        id: 'q_' + Date.now(),
        query,
        depth,
        ts: Date.now(),
      });
    }

    // 2. Append progress message (placeholder investigationId until API responds)
    const progressId = 'prog_' + Date.now();
    const tempInvId = 'pending_' + Date.now();
    inquiryStore.addMessage(inquiryId, {
      kind: 'progress',
      id: progressId,
      investigationId: tempInvId,
      phase: 'investigating' as InvestigationPhase,
      sourcesFound: 0,
      claimsExtracted: 0,
      activities: [makeActivity('phase', 'Starting investigation...')],
      sourcePreviews: [],
      claimPreviews: [],
    });

    try {
      // 3. Start investigation
      const tz = Intl.DateTimeFormat().resolvedOptions().timeZone;
      const lang = navigator.language;
      const { investigationId, abort, done } = await investigate(
        { query, depth, timezone: tz, language: lang },
        {
          onPhaseStart(phase) {
            const phaseLabel = PHASE_MESSAGES[phase] || `Phase: ${phase}`;
            const uiPhase = (phase === 'synthesis' || phase === 'synthesizing' || phase === 'critique')
              ? 'synthesizing' as InvestigationPhase
              : 'investigating' as InvestigationPhase;
            inquiryStore.updateProgressMessage(inquiryId, investigationId, { phase: uiPhase });
            inquiryStore.appendActivity(inquiryId, investigationId, makeActivity('phase', phaseLabel));
          },
          onToolCall(tool, input) {
            inquiryStore.appendActivity(inquiryId, investigationId, toolToActivity(tool, input));
          },
          onSourcesFound(count, sources) {
            const previews = (sources as Array<{ url: string; title: string }>) ?? [];
            inquiryStore.updateProgressMessage(inquiryId, investigationId, { sourcesFound: count });
            for (const s of previews.slice(0, 3)) {
              inquiryStore.appendActivity(inquiryId, investigationId, makeActivity('source', s.title, s.url));
            }
            if (previews.length > 3) {
              inquiryStore.appendActivity(inquiryId, investigationId, makeActivity('source', `...and ${previews.length - 3} more sources`));
            }
          },
          onClaimsExtracted(count, claims) {
            const items = (claims as Array<{ text: string }>) ?? [];
            inquiryStore.updateProgressMessage(inquiryId, investigationId, { claimsExtracted: count });
            for (const c of items.slice(0, 2)) {
              inquiryStore.appendActivity(inquiryId, investigationId, makeActivity('claim', c.text));
            }
            if (items.length > 2) {
              inquiryStore.appendActivity(inquiryId, investigationId, makeActivity('claim', `...and ${items.length - 2} more claims`));
            }
          },
          onAnalysisUpdate() {
            inquiryStore.appendActivity(inquiryId, investigationId, makeActivity('thinking', 'Cross-referencing findings...'));
          },
          // ── v2 event handlers ──
          onQueryClassified(data) {
            inquiryStore.appendActivity(inquiryId, investigationId,
              makeActivity('classify', `Query type: ${data.type}`, JSON.stringify(data)));
          },
          onInquiryPlanned(data) {
            inquiryStore.appendActivity(inquiryId, investigationId,
              makeActivity('plan', `LOI: ${data.question}`, JSON.stringify(data)));
          },
          onInquiryStarted(data) {
            inquiryStore.appendActivity(inquiryId, investigationId,
              makeActivity('search', `Investigating: ${data.question}`, JSON.stringify(data)));
          },
          onEvidenceFound(data) {
            inquiryStore.appendActivity(inquiryId, investigationId,
              makeActivity('evidence', `Found: ${data.title || data.source_url}`, JSON.stringify(data)));
          },
          onInquiryComplete(data) {
            inquiryStore.updateProgressMessage(inquiryId, investigationId, {
              sourcesFound: data.evidence_count,
              claimsExtracted: data.claim_count,
            });
            inquiryStore.appendActivity(inquiryId, investigationId,
              makeActivity('evidence', `LOI complete: ${data.evidence_count} evidence, ${data.claim_count} claims`, JSON.stringify(data)));
          },
          onInquiryKilled(data) {
            inquiryStore.appendActivity(inquiryId, investigationId,
              makeActivity('thinking', `Dead end: ${data.reason}`, JSON.stringify(data)));
          },
          onWorkingModelUpdated(data) {
            inquiryStore.appendActivity(inquiryId, investigationId,
              makeActivity('evaluate', `Confidence: ${Math.round(data.confidence * 100)}% (${data.stability})`, JSON.stringify(data)));
          },
          onCritiqueResult(data) {
            inquiryStore.appendActivity(inquiryId, investigationId,
              makeActivity('critique', data.passed
                ? `Quality passed (${Math.round(data.quality * 100)}%)`
                : `Quality issues: ${data.issues?.[0] || 'needs improvement'}`, JSON.stringify(data)));
          },
          onComplete(r) {
            const result = transformResult(r as unknown as Record<string, unknown>);
            // Mark progress as complete before adding result
            inquiryStore.updateProgressMessage(inquiryId, investigationId, { phase: 'complete' as InvestigationPhase });
            // Append result message
            inquiryStore.addMessage(inquiryId, {
              kind: 'result',
              id: 'res_' + Date.now(),
              investigationId,
              result,
              ts: Date.now(),
            });
            // Persist to legacy store
            investigations.save(result);
            // Clear active
            inquiryStore.setActiveInvestigation(inquiryId, null);
            activeAborts.delete(inquiryId);
            // Dequeue next
            const next = inquiryStore.dequeue(inquiryId);
            if (next) {
              runInvestigation(inquiryId, next.query, next.depth);
            }
          },
          onError(msg) {
            inquiryStore.addMessage(inquiryId, {
              kind: 'error',
              id: 'err_' + Date.now(),
              message: msg,
              ts: Date.now(),
            });
            inquiryStore.setActiveInvestigation(inquiryId, null);
            activeAborts.delete(inquiryId);
            // Dequeue next
            const next = inquiryStore.dequeue(inquiryId);
            if (next) {
              runInvestigation(inquiryId, next.query, next.depth);
            }
          },
        }
      );

      // 4. Update progress message with real investigationId
      inquiryStore.updateProgressMessage(inquiryId, tempInvId, { investigationId });
      inquiryStore.setActiveInvestigation(inquiryId, investigationId);
      activeAborts.set(inquiryId, abort);

      await done;
    } catch (e) {
      // Network error before SSE started
      inquiryStore.addMessage(inquiryId, {
        kind: 'error',
        id: 'err_' + Date.now(),
        message: e instanceof Error ? e.message : 'Failed to start investigation',
        ts: Date.now(),
      });
      inquiryStore.setActiveInvestigation(inquiryId, null);
      activeAborts.delete(inquiryId);
      // Dequeue next
      const next = inquiryStore.dequeue(inquiryId);
      if (next) {
        runInvestigation(inquiryId, next.query, next.depth);
      }
    }
  }

  // ── Inquiry Fast Path (no depth, no InlineProgress) ──
  async function runInquiry(inquiryId: string, query: string) {
    // 1. Add query message (without depth - inquiry mode doesn't have depth)
    inquiryStore.addMessage(inquiryId, {
      kind: 'query',
      id: 'q_' + Date.now(),
      query,
      ts: Date.now(),
    });

    // 2. Add chat response placeholder (streaming)
    const chatId = 'chat_' + Date.now();
    inquiryStore.addMessage(inquiryId, {
      kind: 'chat',
      id: chatId,
      text: '',
      sources: [],
      ts: Date.now(),
      isStreaming: true,
    });

    try {
      // 3. Stream inquiry response
      const lang = navigator.language;
      // Pass the inquiry ID for follow-ups so the engine loads conversation history.
      const isServerInquiry = isPersisted(inquiryId);
      const { abort, done } = streamInquiry(
        query,
        {
          onStart(serverInquiryId) {
            // Sync local inquiry ID with server-generated ID
            inquiryStore.updateInquiryId(inquiryId, serverInquiryId);
            if (selectedId === inquiryId) {
              selectedId = serverInquiryId;
            }
            // Update chatId reference too since the inquiry ID changed
            inquiryId = serverInquiryId;
            // Update URL with the real server inquiry ID
            onNavigate?.('inquiry', serverInquiryId);
          },
          onSearchResults(results) {
            console.log('Search results:', results);
          },
          onChunk(text) {
            // Append chunk to existing chat message
            const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
            const chatMsg = inquiry?.messages.find(m => m.id === chatId);
            if (chatMsg && chatMsg.kind === 'chat') {
              // Update by replacing the message
              inquiryStore.addMessage(inquiryId, {
                ...chatMsg,
                text: chatMsg.text + text,
              });
            }
          },
          onComplete(response, sources) {
            // Finalize chat message
            const inquiry = inquiryStore.inquiries.find(i => i.id === inquiryId);
            const chatMsg = inquiry?.messages.find(m => m.id === chatId);
            if (chatMsg && chatMsg.kind === 'chat') {
              inquiryStore.addMessage(inquiryId, {
                ...chatMsg,
                text: response,
                sources: sources,
                isStreaming: false,
              });
            }
          },
          onError(message) {
            inquiryStore.addMessage(inquiryId, {
              kind: 'error',
              id: 'err_' + Date.now(),
              message,
              ts: Date.now(),
            });
          },
        },
        lang,
        isServerInquiry ? inquiryId : undefined
      );

      activeAborts.set(inquiryId, abort);

      await done;
    } catch (e) {
      inquiryStore.addMessage(inquiryId, {
        kind: 'error',
        id: 'err_' + Date.now(),
        message: e instanceof Error ? e.message : 'Failed to run inquiry',
        ts: Date.now(),
      });
    }

    activeAborts.delete(inquiryId);
  }

  // ── Handlers ──
  /** Returns true if this inquiry has been persisted to the server (has at least one response). */
  function isPersisted(id: string | null): boolean {
    if (!id) return false;
    // Non-inquiry IDs (focuses) are always server-assigned
    if (!id.startsWith('inq_')) return true;
    // Check if the inquiry has any chat response — that means a server round-trip completed
    const inquiry = inquiryStore.inquiries.find(i => i.id === id);
    if (!inquiry) return false;
    return inquiry.messages.some(m => m.kind === 'chat');
  }

  function handleSelect(id: string, type: 'inquiry' | 'research' | 'investigation', escalation?: EscalationResult) {
    selectedId = id;
    selectedType = type;
    // Only push persisted IDs to URL — local placeholders are transient
    if (isPersisted(id)) {
      onNavigate?.(type, id);
    }
    // If coming from escalation with proposals, pass them along
    if (escalation && escalation.proposedEntities.length > 0) {
      pendingProposedEntities = escalation.proposedEntities;
      pendingProposedRelationships = escalation.proposedRelationships;
    } else {
      pendingProposedEntities = [];
      pendingProposedRelationships = [];
    }
  }

  function handleNewInquiry() {
    selectedId = null;
    selectedType = 'inquiry';
    onNavigate?.('inquiry', null);
  }

  function handleSubmit(query: string, depth: InvestigationDepth) {
    if (selectedType !== 'inquiry') return;

    // Lazily create inquiry on first submit
    if (!selectedId) {
      selectedId = inquiryStore.createInquiry();
    }

    const useFastPath = depth === 'quick_check';

    if (activeInquiry?.activeInvestigationId) {
      inquiryStore.enqueue(selectedId, { query, depth });
    } else if (useFastPath) {
      runInquiry(selectedId, query);
    } else {
      runInvestigation(selectedId, query, depth);
    }
  }

  function handleFollowUp(query: string, depth: InvestigationDepth) {
    handleSubmit(query, depth);
  }

  function handleAbort(investigationId: string) {
    if (!selectedId || selectedType !== 'inquiry') return;
    activeAborts.get(selectedId)?.();
    activeAborts.delete(selectedId);
    inquiryStore.setActiveInvestigation(selectedId, null);
    inquiryStore.addMessage(selectedId, {
      kind: 'error',
      id: 'abort_' + Date.now(),
      message: 'Investigation aborted.',
      ts: Date.now(),
    });
  }

  function handleRetry() {
    if (!selectedId || !activeInquiry) return;
    const msgs = activeInquiry.messages;
    const lastQuery = [...msgs].reverse().find(m => m.kind === 'query');
    if (!lastQuery || lastQuery.kind !== 'query') return;

    // Remove everything after the last query (failed progress + error), keep the query
    inquiryStore.removeMessagesAfter(selectedId, lastQuery.id);
    // Re-run using the original mode — inquiry (no depth) goes fast path, investigation retries with depth
    const depth = lastQuery.depth;
    if (!depth || depth === 'quick_check') {
      runInquiry(selectedId, lastQuery.query);
    } else {
      runInvestigation(selectedId, lastQuery.query, depth, true);
    }
  }

  function handleSearch() {
    showSearch = !showSearch;
    if (!showSearch) {
      searchQuery = '';
    }
  }

  function handleSettings() {
    showSettings = true;
  }

  function handleDeleteInquiry(id: string) {
    // Abort any active investigation for this inquiry
    activeAborts.get(id)?.();
    activeAborts.delete(id);
    // Delete from store
    inquiryStore.deleteInquiry(id);
    // If we deleted the selected inquiry, select the next one or clear
    if (selectedId === id) {
      const remaining = inquiryStore.inquiries;
      selectedId = remaining.length > 0 ? remaining[0].id : null;
      selectedType = 'inquiry';
      onNavigate?.('inquiry', selectedId);
    }
  }

  async function handleNewFocus(type: FocusType) {
    const defaultTitle = type === 'research' ? 'New Research' : 'New Investigation';
    const title = prompt(`${type === 'research' ? 'Research' : 'Investigation'} title:`, defaultTitle);
    if (!title) return; // User cancelled

    try {
      const focus = await focusStore.createFocus(type, title);
      selectedId = focus.id;
      selectedType = type;
    } catch (e) {
      console.error(`[NewFocus] Failed to create ${type}:`, e);
    }
  }

  async function handleDeleteFocus(id: string) {
    await focusStore.deleteFocus(id);
    if (selectedId === id) {
      selectedId = null;
      selectedType = 'inquiry';
      onNavigate?.('inquiry', null);
    }
  }
</script>

<div class="iw">
  {#if showSearch}
    <div class="search-bar">
      <input
        type="text"
        placeholder="Search inquiries..."
        bind:value={searchQuery}
        class="search-input"
      />
    </div>
  {/if}

  <Sidebar
    selectedId={selectedId}
    onSelect={handleSelect}
    onNewInquiry={handleNewInquiry}
    onNewFocus={handleNewFocus}
    onSearch={handleSearch}
    onSettings={handleSettings}
    onDeleteInquiry={handleDeleteInquiry}
    onDeleteFocus={handleDeleteFocus}
    {onSwitchView}
  />

  <div class="iw-main">
    {#if selectedType === 'inquiry'}
      {#key selectedId}
        <InquiryView
          inquiry={activeInquiry}
          onFollowUp={handleFollowUp}
          onAbort={handleAbort}
          onRetry={handleRetry}
          onNavigate={handleSelect}
        />
        <InquiryInput
          {isRunning}
          {queueLength}
          showDepth={currentDepth !== 'quick_check'}
          bind:depth={currentDepth}
          onSubmit={handleSubmit}
        />
      {/key}
    {:else if selectedType === 'research' && selectedId}
      <ResearchWorkspaceView
        focusId={selectedId}
        initialProposedEntities={pendingProposedEntities}
        initialProposedRelationships={pendingProposedRelationships}
        onNotFound={() => { selectedId = null; selectedType = 'inquiry'; }}
        onProposalsConsumed={() => { pendingProposedEntities = []; pendingProposedRelationships = []; }}
      />
    {:else if selectedType === 'investigation' && selectedId}
      <InvestigationFocusView focusId={selectedId} onNotFound={() => { selectedId = null; selectedType = 'inquiry'; }} />
    {/if}
  </div>
</div>

{#if showSettings}
  <div class="modal-overlay" role="dialog" aria-modal="true">
    <div class="modal-content">
      <button class="modal-close" onclick={() => showSettings = false} aria-label="Close settings">
        &times;
      </button>
      <SettingsModal />
    </div>
  </div>
{/if}

<style>
  .iw {
    display: flex;
    height: 100%;
    overflow: hidden;
  }

  .iw-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .placeholder {
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    height: 100%;
    padding: 32px;
    text-align: center;
  }

  .placeholder h2 {
    margin: 0 0 8px;
    font-size: 18px;
    font-weight: 600;
    color: var(--text-primary);
  }

  .placeholder p {
    margin: 0;
    font-size: 14px;
    color: var(--text-muted);
  }

  /* ── Settings modal ── */
  .modal-overlay {
    position: fixed;
    inset: 0;
    z-index: 1000;
    display: flex;
    align-items: center;
    justify-content: center;
    background: var(--overlay-bg);
    backdrop-filter: blur(4px);
    -webkit-backdrop-filter: blur(4px);
  }

  .modal-content {
    position: relative;
    width: 90%;
    max-width: 640px;
    max-height: 85vh;
    overflow-y: auto;
    background: var(--bg-primary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    padding: 24px;
    box-shadow: var(--shadow-lg);
  }

  .modal-close {
    position: absolute;
    top: 12px;
    right: 12px;
    width: 32px;
    height: 32px;
    display: flex;
    align-items: center;
    justify-content: center;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    font-size: 20px;
    cursor: pointer;
    transition: background 0.12s, color 0.12s;
  }

  .modal-close:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
</style>
