<script lang="ts">
  import type { InvestigationDepth, InvestigationPhase } from '../types/investigation';
  import type { ActivityEntry } from '../types/thread';
  import { investigate } from '../api/investigation';
  import { investigations } from '../stores/investigations';
  import { threadStore } from '../stores/threads.svelte';
  import { transformResult } from '../utils/transformResult';

  import ThreadSidebar from './investigation/ThreadSidebar.svelte';
  import ThreadView from './investigation/ThreadView.svelte';
  import ThreadInput from './investigation/ThreadInput.svelte';

  // ── State ──
  let activeThreadId: string | null = $state(null);
  let activitySeq = 0;

  // Track abort functions per thread (for concurrent investigations)
  let activeAborts: Map<string, () => void> = $state(new Map());

  // ── Derived ──
  let threads = $derived(threadStore.threads);
  let activeThread = $derived(threads.find(t => t.id === activeThreadId) ?? null);
  let isRunning = $derived(activeThread?.activeInvestigationId !== null);
  let queueLength = $derived(activeThread?.queue.length ?? 0);

  // ── Init: select most recent thread or create one ──
  $effect(() => {
    if (activeThreadId === null) {
      if (threads.length > 0) {
        activeThreadId = threads[0].id;
      } else {
        activeThreadId = threadStore.createThread();
      }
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

  // ── Core: run an investigation in a thread ──
  async function runInvestigation(threadId: string, query: string, depth: InvestigationDepth, skipQuery = false) {
    // 1. Append query message (unless retrying — query already shown)
    if (!skipQuery) {
      threadStore.addMessage(threadId, {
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
    threadStore.addMessage(threadId, {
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
            threadStore.updateProgressMessage(threadId, investigationId, { phase: uiPhase });
            threadStore.appendActivity(threadId, investigationId, makeActivity('phase', phaseLabel));
          },
          onToolCall(tool, input) {
            threadStore.appendActivity(threadId, investigationId, toolToActivity(tool, input));
          },
          onSourcesFound(count, sources) {
            const previews = (sources as Array<{ url: string; title: string }>) ?? [];
            threadStore.updateProgressMessage(threadId, investigationId, { sourcesFound: count });
            for (const s of previews.slice(0, 3)) {
              threadStore.appendActivity(threadId, investigationId, makeActivity('source', s.title, s.url));
            }
            if (previews.length > 3) {
              threadStore.appendActivity(threadId, investigationId, makeActivity('source', `...and ${previews.length - 3} more sources`));
            }
          },
          onClaimsExtracted(count, claims) {
            const items = (claims as Array<{ text: string }>) ?? [];
            threadStore.updateProgressMessage(threadId, investigationId, { claimsExtracted: count });
            for (const c of items.slice(0, 2)) {
              threadStore.appendActivity(threadId, investigationId, makeActivity('claim', c.text));
            }
            if (items.length > 2) {
              threadStore.appendActivity(threadId, investigationId, makeActivity('claim', `...and ${items.length - 2} more claims`));
            }
          },
          onAnalysisUpdate() {
            threadStore.appendActivity(threadId, investigationId, makeActivity('thinking', 'Cross-referencing findings...'));
          },
          // ── v2 event handlers ──
          onQueryClassified(data) {
            threadStore.appendActivity(threadId, investigationId,
              makeActivity('classify', `Query type: ${data.type}`, JSON.stringify(data)));
          },
          onInquiryPlanned(data) {
            threadStore.appendActivity(threadId, investigationId,
              makeActivity('plan', `LOI: ${data.question}`, JSON.stringify(data)));
          },
          onInquiryStarted(data) {
            threadStore.appendActivity(threadId, investigationId,
              makeActivity('search', `Investigating: ${data.question}`, JSON.stringify(data)));
          },
          onEvidenceFound(data) {
            threadStore.appendActivity(threadId, investigationId,
              makeActivity('evidence', `Found: ${data.title || data.source_url}`, JSON.stringify(data)));
          },
          onInquiryComplete(data) {
            threadStore.updateProgressMessage(threadId, investigationId, {
              sourcesFound: data.evidence_count,
              claimsExtracted: data.claim_count,
            });
            threadStore.appendActivity(threadId, investigationId,
              makeActivity('evidence', `LOI complete: ${data.evidence_count} evidence, ${data.claim_count} claims`, JSON.stringify(data)));
          },
          onInquiryKilled(data) {
            threadStore.appendActivity(threadId, investigationId,
              makeActivity('thinking', `Dead end: ${data.reason}`, JSON.stringify(data)));
          },
          onWorkingModelUpdated(data) {
            threadStore.appendActivity(threadId, investigationId,
              makeActivity('evaluate', `Confidence: ${Math.round(data.confidence * 100)}% (${data.stability})`, JSON.stringify(data)));
          },
          onCritiqueResult(data) {
            threadStore.appendActivity(threadId, investigationId,
              makeActivity('critique', data.passed
                ? `Quality passed (${Math.round(data.quality * 100)}%)`
                : `Quality issues: ${data.issues?.[0] || 'needs improvement'}`, JSON.stringify(data)));
          },
          onComplete(r) {
            const result = transformResult(r as unknown as Record<string, unknown>);
            // Mark progress as complete before adding result
            threadStore.updateProgressMessage(threadId, investigationId, { phase: 'complete' as InvestigationPhase });
            // Append result message
            threadStore.addMessage(threadId, {
              kind: 'result',
              id: 'res_' + Date.now(),
              investigationId,
              result,
              ts: Date.now(),
            });
            // Persist to legacy store
            investigations.save(result);
            // Clear active
            threadStore.setActiveInvestigation(threadId, null);
            activeAborts.delete(threadId);
            // Dequeue next
            const next = threadStore.dequeue(threadId);
            if (next) {
              runInvestigation(threadId, next.query, next.depth);
            }
          },
          onError(msg) {
            threadStore.addMessage(threadId, {
              kind: 'error',
              id: 'err_' + Date.now(),
              message: msg,
              ts: Date.now(),
            });
            threadStore.setActiveInvestigation(threadId, null);
            activeAborts.delete(threadId);
            // Dequeue next
            const next = threadStore.dequeue(threadId);
            if (next) {
              runInvestigation(threadId, next.query, next.depth);
            }
          },
        }
      );

      // 4. Update progress message with real investigationId
      threadStore.updateProgressMessage(threadId, tempInvId, { investigationId });
      threadStore.setActiveInvestigation(threadId, investigationId);
      activeAborts.set(threadId, abort);

      await done;
    } catch (e) {
      // Network error before SSE started
      threadStore.addMessage(threadId, {
        kind: 'error',
        id: 'err_' + Date.now(),
        message: e instanceof Error ? e.message : 'Failed to start investigation',
        ts: Date.now(),
      });
      threadStore.setActiveInvestigation(threadId, null);
      activeAborts.delete(threadId);
      // Dequeue next
      const next = threadStore.dequeue(threadId);
      if (next) {
        runInvestigation(threadId, next.query, next.depth);
      }
    }
  }

  // ── Handlers ──
  function handleSubmit(query: string, depth: InvestigationDepth) {
    if (!activeThreadId) return;
    if (activeThread?.activeInvestigationId) {
      // Queue it
      threadStore.enqueue(activeThreadId, { query, depth });
    } else {
      runInvestigation(activeThreadId, query, depth);
    }
  }

  function handleFollowUp(query: string, depth: InvestigationDepth) {
    handleSubmit(query, depth);
  }

  function handleAbort(investigationId: string) {
    if (!activeThreadId) return;
    activeAborts.get(activeThreadId)?.();
    activeAborts.delete(activeThreadId);
    threadStore.setActiveInvestigation(activeThreadId, null);
    threadStore.addMessage(activeThreadId, {
      kind: 'error',
      id: 'abort_' + Date.now(),
      message: 'Investigation aborted.',
      ts: Date.now(),
    });
  }

  function handleRetry() {
    if (!activeThreadId || !activeThread) return;
    const msgs = activeThread.messages;
    const lastQuery = [...msgs].reverse().find(m => m.kind === 'query');
    if (!lastQuery || lastQuery.kind !== 'query') return;

    // Remove everything after the last query (failed progress + error), keep the query
    threadStore.removeMessagesAfter(activeThreadId, lastQuery.id);
    // Re-run — skip adding query message since it's already there
    runInvestigation(activeThreadId, lastQuery.query, lastQuery.depth, true);
  }

  function handleNewThread() {
    activeThreadId = threadStore.createThread();
  }

  function handleSelectThread(id: string) {
    activeThreadId = id;
  }

  function handleDeleteThread(id: string) {
    // Abort if running
    activeAborts.get(id)?.();
    activeAborts.delete(id);
    threadStore.deleteThread(id);
    // Select another thread
    if (activeThreadId === id) {
      const remaining = threads.filter(t => t.id !== id);
      if (remaining.length > 0) {
        activeThreadId = remaining[0].id;
      } else {
        activeThreadId = threadStore.createThread();
      }
    }
  }
</script>

<div class="iw">
  <ThreadSidebar
    {threads}
    {activeThreadId}
    onSelect={handleSelectThread}
    onNew={handleNewThread}
    onDelete={handleDeleteThread}
  />

  <div class="iw-main">
    {#if activeThread}
      {#key activeThreadId}
        <ThreadView
          thread={activeThread}
          onFollowUp={handleFollowUp}
          onAbort={handleAbort}
          onRetry={handleRetry}
        />
        <ThreadInput
          {isRunning}
          {queueLength}
          onSubmit={handleSubmit}
        />
      {/key}
    {/if}
  </div>
</div>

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
</style>
