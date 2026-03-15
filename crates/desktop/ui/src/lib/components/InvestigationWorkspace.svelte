<script lang="ts">
  import type { InvestigationDepth, InvestigationPhase } from '../types/investigation';
  import type { ActivityEntry } from '../types/inquiry';
  import { investigate } from '../api/investigation';
  import { streamInquiry } from '../api/inquiry';
  import { investigations } from '../stores/investigations';
  import { inquiryStore } from '../stores/inquiries.svelte';
  import { transformResult } from '../utils/transformResult';

  import InquirySidebar from './investigation/InquirySidebar.svelte';
  import InquiryView from './investigation/InquiryView.svelte';
  import InquiryInput from './investigation/InquiryInput.svelte';

  // ── State ──
  let activeInquiryId: string | null = $state(null);
  let activitySeq = 0;
  let currentDepth: InvestigationDepth = $state('quick_check'); // Default to inquiry fast path

  // Track abort functions per inquiry (for concurrent investigations)
  let activeAborts: Map<string, () => void> = $state(new Map());

  // ── Derived ──
  let inquiries = $derived(inquiryStore.inquiries);
  let activeInquiry = $derived(inquiries.find(t => t.id === activeInquiryId) ?? null);
  let isRunning = $derived(activeInquiry?.activeInvestigationId !== null);
  let queueLength = $derived(activeInquiry?.queue.length ?? 0);

  // ── Init: select most recent inquiry or create one ──
  $effect(() => {
    if (activeInquiryId === null) {
      if (inquiries.length > 0) {
        activeInquiryId = inquiries[0].id;
      } else {
        activeInquiryId = inquiryStore.createInquiry();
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
      const { abort, done } = streamInquiry(
        query,
        {
          onStart(inquiryId) {
            console.log('Inquiry started:', inquiryId);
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
        lang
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
  function handleSubmit(query: string, depth: InvestigationDepth) {
    if (!activeInquiryId) return;

    // Check if depth is explicitly set to something other than default (investigation)
    // If depth is investigation or deep, use full investigation pipeline
    // Otherwise (quick_check or undefined), use inquiry fast path
    const useFastPath = depth === 'quick_check';

    if (activeInquiry?.activeInvestigationId) {
      // Queue it
      inquiryStore.enqueue(activeInquiryId, { query, depth });
    } else if (useFastPath) {
      // Use inquiry fast path (no depth, no InlineProgress)
      runInquiry(activeInquiryId, query);
    } else {
      // Use full investigation pipeline
      runInvestigation(activeInquiryId, query, depth);
    }
  }

  function handleFollowUp(query: string, depth: InvestigationDepth) {
    handleSubmit(query, depth);
  }

  function handleAbort(investigationId: string) {
    if (!activeInquiryId) return;
    activeAborts.get(activeInquiryId)?.();
    activeAborts.delete(activeInquiryId);
    inquiryStore.setActiveInvestigation(activeInquiryId, null);
    inquiryStore.addMessage(activeInquiryId, {
      kind: 'error',
      id: 'abort_' + Date.now(),
      message: 'Investigation aborted.',
      ts: Date.now(),
    });
  }

  function handleRetry() {
    if (!activeInquiryId || !activeInquiry) return;
    const msgs = activeInquiry.messages;
    const lastQuery = [...msgs].reverse().find(m => m.kind === 'query');
    if (!lastQuery || lastQuery.kind !== 'query') return;

    // Remove everything after the last query (failed progress + error), keep the query
    inquiryStore.removeMessagesAfter(activeInquiryId, lastQuery.id);
    // Re-run — skip adding query message since it's already there
    runInvestigation(activeInquiryId, lastQuery.query, lastQuery.depth, true);
  }

  function handleNewInquiry() {
    activeInquiryId = inquiryStore.createInquiry();
  }

  function handleSelectInquiry(id: string) {
    activeInquiryId = id;
  }

  function handleDeleteInquiry(id: string) {
    // Abort if running
    activeAborts.get(id)?.();
    activeAborts.delete(id);
    inquiryStore.deleteInquiry(id);
    // Select another inquiry
    if (activeInquiryId === id) {
      const remaining = inquiries.filter(t => t.id !== id);
      if (remaining.length > 0) {
        activeInquiryId = remaining[0].id;
      } else {
        activeInquiryId = inquiryStore.createInquiry();
      }
    }
  }
</script>

<div class="iw">
  <InquirySidebar
    {inquiries}
    activeInquiryId={activeInquiryId}
    onSelect={handleSelectInquiry}
    onNew={handleNewInquiry}
    onDelete={handleDeleteInquiry}
  />

  <div class="iw-main">
    {#if activeInquiry}
      {#key activeInquiryId}
        <InquiryView
          inquiry={activeInquiry}
          onFollowUp={handleFollowUp}
          onAbort={handleAbort}
          onRetry={handleRetry}
        />
        <InquiryInput
          {isRunning}
          {queueLength}
          showDepth={currentDepth !== 'quick_check'}
          bind:depth={currentDepth}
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
