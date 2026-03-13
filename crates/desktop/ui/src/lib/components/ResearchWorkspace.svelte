<script lang="ts">
  import { marked } from 'marked';
  import type { ResearchMode } from '../api';
  import { deepResearch, streamResearchQuerySSE, streamChatSSE, getWorkspaceGraph, type ResearchSource } from '../api';
  import type { EvidenceEntity } from '../types/kg';
  import EvidencePanel from './EvidencePanel.svelte';
  import TheoryManager from './TheoryManager.svelte';
  import GraphSyncBanner from './GraphSyncBanner.svelte';
  import ModeAnswer from './ModeAnswer.svelte';

  interface Props {
    mode: ResearchMode;
    onModeChange: (mode: ResearchMode) => void;
    onPromoteToWorkspace?: (data: { query: string; sources: Array<{ url: string; title: string }> }) => void;
    /** When set, KG panels are enabled for this workspace */
    workspaceId?: string | null;
  }

  let { mode, onModeChange, onPromoteToWorkspace, workspaceId = null }: Props = $props();

  // ── KG local tab state ──
  type LocalTab = 'research' | 'evidence' | 'theories';
  let localTab: LocalTab = $state('research');

  let graphEntities: EvidenceEntity[] = $state([]);
  let graphPartial = $state(false);
  let graphLagMs: number | null = $state(null);
  let graphDegraded = $state(false);

  $effect(() => {
    if (!workspaceId) return;
    getWorkspaceGraph(workspaceId).then(g => {
      graphEntities = g.entities;
      graphPartial = g.meta.partial_graph;
      graphLagMs = g.meta.graph_lag_ms;
      graphDegraded = g.meta.graph_source === 'unavailable';
    }).catch(() => {});
  });

  const modes: ResearchMode[] = ['research', 'deep', 'defluff', 'primary', 'compare', 'corpus'];

  // ── Mode configs ──
  interface ModeConfig {
    label: string;
    description: string;
    placeholder: string;
    starters: string[];
    icon: string;
    accent: string;
    accentBg: string;
  }

  const modeConfigs: Record<ResearchMode, ModeConfig> = {
    research: {
      label: 'Research',
      description: 'Sourced answers with cited evidence from across the web',
      placeholder: 'Ask any question — we\'ll find and cite real sources...',
      icon: '\u{1F50D}',
      accent: 'var(--accent-primary)',
      accentBg: 'rgba(122, 184, 230, 0.12)',
      starters: [
        'What happened with the latest policy change?',
        'Who are the key players in this situation?',
        'What does the evidence say about this claim?',
      ],
    },
    deep: {
      label: 'Deep Research',
      description: 'Multi-step investigation \u2014 follows citation chains and cross-references sources recursively',
      placeholder: 'Enter a complex topic for deep investigation...',
      icon: '\u{1F9EC}',
      accent: '#a78bfa',
      accentBg: 'rgba(167, 139, 250, 0.12)',
      starters: [
        'Trace the origins and funding of this organization',
        'Map the timeline of events leading to this decision',
        'Who benefits from this narrative and why?',
      ],
    },
    defluff: {
      label: 'De-Fluff',
      description: 'Strips opinion, emotional language, and spin \u2014 leaves only verifiable facts',
      placeholder: 'Paste an article URL or text to extract just the facts...',
      icon: '\u2702\uFE0F',
      accent: '#f59e0b',
      accentBg: 'rgba(245, 158, 11, 0.12)',
      starters: [
        'Strip emotional language from this report',
        'What are the verifiable claims in this piece?',
        'Separate fact from opinion in this article',
      ],
    },
    primary: {
      label: 'Primary Source',
      description: 'Bypasses commentary \u2014 retrieves origin documents, court filings, and official records',
      placeholder: 'What topic needs primary source verification?',
      icon: '\u{1F3DB}\uFE0F',
      accent: '#34d399',
      accentBg: 'rgba(52, 211, 153, 0.12)',
      starters: [
        'Find the original government documents on this policy',
        'Locate the court filings related to this case',
        'What do official statistics say about this trend?',
      ],
    },
    compare: {
      label: 'Compare Narratives',
      description: 'Side-by-side analysis of how different outlets frame the same story',
      placeholder: 'Enter a topic to compare how outlets frame it...',
      icon: '\u{1F504}',
      accent: '#f472b6',
      accentBg: 'rgba(244, 114, 182, 0.12)',
      starters: [
        'How do left vs right media cover this story?',
        'Compare international vs domestic reporting on this',
        'What facts are each side omitting?',
      ],
    },
    corpus: {
      label: 'Corpus',
      description: 'Combine your saved sources with web research for deeper synthesis',
      placeholder: 'Search across your saved sources and the web...',
      icon: '\u{1F4DA}',
      accent: '#fb923c',
      accentBg: 'rgba(251, 146, 60, 0.12)',
      starters: [
        'Cross-reference my saved sources on this topic',
        'What do my sources say vs current web results?',
        'Synthesize everything I have on this subject',
      ],
    },
  };

  let currentConfig = $derived(modeConfigs[mode]);

  // ── marked configuration ──
  marked.setOptions({
    breaks: true,
    gfm: true,
  });

  // ── Messages state ──
  interface ResearchMessage {
    id: string;
    role: 'user' | 'assistant';
    content: string;
    sources: ResearchSource[];
    created_at: string;
    isStreaming?: boolean;
    isComplete?: boolean;
  }

  const SESSION_KEY = 'veracity:research-session';

  function loadSession(): ResearchMessage[] {
    try {
      const raw = localStorage.getItem(SESSION_KEY);
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      return Array.isArray(parsed) ? parsed.filter((m: ResearchMessage) => !m.isStreaming) : [];
    } catch { return []; }
  }

  function saveSession(msgs: ResearchMessage[]) {
    try {
      localStorage.setItem(SESSION_KEY, JSON.stringify(msgs.filter(m => !m.isStreaming)));
    } catch {}
  }

  let messages: ResearchMessage[] = $state(loadSession());
  let inputValue = $state('');
  let isLoading = $state(false);
  let cancelled = $state(false);
  let currentStreamAbort: (() => void) | null = $state(null);
  let searchStatus = $state('');
  let showSourcesPanel = $state(false);

  // Progressive reveal state
  let revealTimer: ReturnType<typeof setInterval> | null = null;

  $effect(() => { saveSession(messages); });
  $effect(() => { return () => { cancelled = true; clearReveal(); }; });

  let latestAssistantSources = $derived(([...messages].reverse().find(m => m.role === 'assistant')?.sources) ?? []);
  let primarySourceCount = $derived(latestAssistantSources.filter(s => s.is_primary).length);
  let hasMessages = $derived(messages.length > 0);
  let hasSources = $derived(latestAssistantSources.length > 0);

  // Show sources panel with a delay so it slides in after content starts
  $effect(() => {
    if (hasSources && hasMessages) {
      showSourcesPanel = true;
    } else {
      showSourcesPanel = false;
    }
  });

  // ── Progressive text reveal ──
  function clearReveal() {
    if (revealTimer) { clearInterval(revealTimer); revealTimer = null; }
  }

  function revealProgressively(fullText: string, sources: ResearchSource[]) {
    clearReveal();
    const words = fullText.split(/(\s+)/);
    let idx = 0;
    const BATCH = 4;
    const TICK = 25;

    revealTimer = setInterval(() => {
      if (idx >= words.length || cancelled) {
        clearReveal();
        messages = messages.map((m, i) =>
          i === messages.length - 1
            ? { ...m, content: fullText, sources, isStreaming: false, isComplete: true }
            : m
        );
        isLoading = false;
        return;
      }
      const end = Math.min(idx + BATCH, words.length);
      const revealed = words.slice(0, end).join('');
      idx = end;
      messages = messages.map((m, i) =>
        i === messages.length - 1 ? { ...m, content: revealed } : m
      );
    }, TICK);
  }

  // ── Submit ──
  async function handleSubmit() {
    if (!inputValue.trim() || isLoading) return;

    cancelled = false;
    searchStatus = mode === 'research' ? 'Thinking...' : 'Searching the web...';

    const userMessage: ResearchMessage = {
      id: crypto.randomUUID(),
      role: 'user',
      content: inputValue.trim(),
      sources: [],
      created_at: new Date().toISOString(),
    };

    messages = [...messages, userMessage];
    inputValue = '';
    isLoading = true;

    const assistantMessage: ResearchMessage = {
      id: crypto.randomUUID(),
      role: 'assistant',
      content: '',
      sources: [],
      created_at: new Date().toISOString(),
      isStreaming: true,
    };
    messages = [...messages, assistantMessage];

    try {
      if (mode === 'deep') {
        searchStatus = 'Running deep investigation...';
        const result = await deepResearch(userMessage.content);
        searchStatus = 'Synthesizing findings...';
        messages = messages.map((m, i) =>
          i === messages.length - 1 ? { ...m, sources: result.sources } : m
        );
        revealProgressively(result.answer, result.sources);
      } else if (mode === 'research') {
        // Default mode: conversational LLM chat (no web search)
        searchStatus = 'Thinking...';

        // Build conversation history for context
        const chatHistory = messages
          .filter(m => m.role === 'user' || (m.role === 'assistant' && m.isComplete))
          .map(m => ({ role: m.role, content: m.content }));

        const { abort, done } = streamChatSSE(
          chatHistory,
          {
            onStatus(status) {
              if (cancelled) return;
              searchStatus = status === 'thinking' ? 'Thinking...' : status;
            },
            onDelta(text) {
              if (cancelled) return;
              searchStatus = '';
              messages = messages.map((m, i) =>
                i === messages.length - 1
                  ? { ...m, content: text, isStreaming: true }
                  : m
              );
            },
            onDone(text) {
              if (cancelled) return;
              searchStatus = '';
              messages = messages.map((m, i) =>
                i === messages.length - 1
                  ? { ...m, content: text, isStreaming: false, isComplete: true, sources: [] }
                  : m
              );
              isLoading = false;
            },
            onError(error) {
              console.error('Chat error:', error);
              messages = messages.map((m, i) =>
                i === messages.length - 1
                  ? { ...m, content: `Error: ${error}`, isStreaming: false, isComplete: true }
                  : m
              );
              isLoading = false;
              searchStatus = '';
            },
          },
        );
        currentStreamAbort = abort;
        await done;
        currentStreamAbort = null;
        // If onDone wasn't called, finalize
        if (isLoading) {
          const lastMsg = messages[messages.length - 1];
          if (lastMsg?.content) {
            messages = messages.map((m, i) =>
              i === messages.length - 1
                ? { ...m, isStreaming: false, isComplete: true }
                : m
            );
          }
          isLoading = false;
          searchStatus = '';
        }
      } else {
        // Specialized modes (defluff, primary, compare, corpus): use web search
        searchStatus = 'Searching the web...';
        let pendingSources: ResearchSource[] = [];
        let fullAnswer = '';

        const { abort, done } = streamResearchQuerySSE(
          { query: userMessage.content, mode },
          {
            onStatus(status) {
              if (cancelled) return;
              if (status === 'searching') searchStatus = 'Searching the web...';
              else if (status === 'reading') searchStatus = 'Reading sources...';
              else if (status === 'synthesizing') searchStatus = 'Synthesizing answer...';
              else searchStatus = status;
            },
            onSources(sources) {
              if (cancelled) return;
              pendingSources = sources;
              searchStatus = `Found ${sources.length} sources — synthesizing...`;
              messages = messages.map((m, i) =>
                i === messages.length - 1 ? { ...m, sources } : m
              );
            },
            onAnswer(answer) {
              if (cancelled) return;
              fullAnswer = answer;
              searchStatus = '';
            },
            onDone(result) {
              if (cancelled) return;
              searchStatus = '';
              const finalSources = result.sources.length > 0 ? result.sources : pendingSources;
              revealProgressively(result.answer, finalSources);
            },
            onError(error) {
              console.error('Research stream error:', error);
              messages = messages.map((m, i) =>
                i === messages.length - 1
                  ? { ...m, content: `Error: ${error}`, isStreaming: false, isComplete: true }
                  : m
              );
              isLoading = false;
              searchStatus = '';
            },
          },
        );
        currentStreamAbort = abort;
        await done;
        currentStreamAbort = null;
        if (fullAnswer && isLoading) {
          revealProgressively(fullAnswer, pendingSources);
        }
      }
    } catch (error) {
      console.error('Research failed:', error);
      messages = messages.map((m, i) =>
        i === messages.length - 1
          ? { ...m, content: `Error: ${error instanceof Error ? error.message : 'Unknown error'}`, isStreaming: false, isComplete: true }
          : m
      );
      isLoading = false;
      searchStatus = '';
    }
  }

  function cancelGeneration() {
    cancelled = true;
    clearReveal();
    currentStreamAbort?.();
    currentStreamAbort = null;
    messages = messages.map((m, i) =>
      i === messages.length - 1 ? { ...m, isStreaming: false, isComplete: true } : m
    );
    isLoading = false;
    searchStatus = '';
  }

  async function regenerateResponse() {
    let lastUserIdx = -1;
    for (let i = messages.length - 1; i >= 0; i--) {
      if (messages[i].role === 'user') { lastUserIdx = i; break; }
    }
    if (lastUserIdx === -1) return;
    const query = messages[lastUserIdx].content;
    messages = messages.slice(0, lastUserIdx);
    inputValue = query;
    await handleSubmit();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSubmit();
    }
  }

  function clearConversation() {
    clearReveal();
    messages = [];
    searchStatus = '';
    localStorage.removeItem(SESSION_KEY);
  }

  function promoteToWorkspace() {
    if (!onPromoteToWorkspace || messages.length === 0) return;
    const firstUserMsg = messages.find(m => m.role === 'user');
    const query = firstUserMsg?.content ?? 'Research Session';
    const sourceMap = new Map<string, { url: string; title: string }>();
    for (const m of messages) {
      if (m.role === 'assistant') {
        for (const s of m.sources) {
          if (!sourceMap.has(s.url)) sourceMap.set(s.url, { url: s.url, title: s.title });
        }
      }
    }
    onPromoteToWorkspace({ query, sources: [...sourceMap.values()] });
  }

  let canPromote = $derived(messages.length > 0 && messages.some(m => m.role === 'assistant' && m.isComplete));

  // ── Markdown ──
  function extractAnswer(content: string): string {
    let text = content;
    // Strip <think>...</think> reasoning blocks (MiniMax, DeepSeek-R1, etc.)
    text = text.replace(/<think>[\s\S]*?<\/think>/g, '');
    // Strip unclosed <think> block (truncated response)
    text = text.replace(/<think>[\s\S]*$/g, '');
    const thinkingMatch = text.match(/Thinking:[\s\S]*?---\s*(.*)/i);
    if (thinkingMatch) text = thinkingMatch[1]?.trim() ?? text;
    text = text.replace(/\n*#{0,3}\s*Sources:\s*[\s\S]*$/i, '').trimEnd();
    text = text.replace(/^(?:#{0,3}\s*)?Research Results:.*\n*/i, '');
    text = text.replace(/^Found \d+ sources?\.?\s*\n*/i, '');
    text = text.replace(/^(?:#{0,3}\s*)?Summary:\s*\n*/i, '');
    return text.trim();
  }

  function renderMarkdown(content: string): string {
    return marked.parse(content, { async: false }) as string;
  }
</script>

<div class="rw">
  <div class="rw-main">
    <!-- ── Top bar: mode pills + actions ── -->
    <div class="rw-topbar">
      <div class="rw-topbar-modes">
        {#if workspaceId}
          <button
            class="rw-pill"
            class:active={localTab === 'research'}
            onclick={() => { localTab = 'research'; }}
          >
            Research
          </button>
          <button
            class="rw-pill"
            class:active={localTab === 'evidence'}
            onclick={() => { localTab = 'evidence'; }}
            style={localTab === 'evidence' ? '--pill-accent: var(--accent-success); --pill-bg: rgba(95, 191, 139, 0.12)' : ''}
          >
            Evidence
          </button>
          <button
            class="rw-pill"
            class:active={localTab === 'theories'}
            onclick={() => { localTab = 'theories'; }}
            style={localTab === 'theories' ? '--pill-accent: var(--accent-success); --pill-bg: rgba(95, 191, 139, 0.12)' : ''}
          >
            Theories
          </button>
          {#if localTab === 'research'}
            <div class="rw-pill-divider"></div>
            {#each modes as m}
              <button
                class="rw-pill"
                class:active={mode === m}
                onclick={() => onModeChange(m)}
                style={mode === m ? `--pill-accent: ${modeConfigs[m].accent}; --pill-bg: ${modeConfigs[m].accentBg}` : ''}
              >
                <span class="rw-pill-icon">{modeConfigs[m].icon}</span>
                {modeConfigs[m].label}
              </button>
            {/each}
          {/if}
        {:else}
          {#each modes as m}
            <button
              class="rw-pill"
              class:active={mode === m}
              onclick={() => onModeChange(m)}
              style={mode === m ? `--pill-accent: ${modeConfigs[m].accent}; --pill-bg: ${modeConfigs[m].accentBg}` : ''}
            >
              <span class="rw-pill-icon">{modeConfigs[m].icon}</span>
              {modeConfigs[m].label}
            </button>
          {/each}
        {/if}
      </div>
      <div class="rw-topbar-right">
        {#if canPromote && onPromoteToWorkspace}
          <button class="rw-action" onclick={promoteToWorkspace}>
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M3 7v10a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-2H5a2 2 0 0 0-2 2z"/></svg>
            Casefile
          </button>
        {/if}
        {#if hasMessages}
          <button class="rw-action" onclick={clearConversation} title="New session">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M12 5v14M5 12h14"/></svg>
          </button>
        {/if}
      </div>
    </div>

    <!-- ── KG panels ── -->
    {#if workspaceId && localTab === 'evidence'}
      <div class="rw-kg-panel">
        <EvidencePanel {workspaceId} />
      </div>
    {:else if workspaceId && localTab === 'theories'}
      <div class="rw-kg-panel">
        <TheoryManager {workspaceId} entities={graphEntities} />
      </div>
    {:else}

    <!-- ── Graph sync banner (research tab only) ── -->
    {#if workspaceId && localTab === 'research' && (graphPartial || graphDegraded)}
      <GraphSyncBanner partialGraph={graphPartial} lagMs={graphLagMs} degraded={graphDegraded} />
    {/if}

    {#if !hasMessages}
      <!-- ── Empty state ── -->
      <div class="rw-empty">
        <div class="rw-empty-inner">
          <div class="rw-empty-header">
            <span class="rw-mode-badge" style="background: {currentConfig.accentBg}; color: {currentConfig.accent}">
              <span class="rw-mode-icon">{currentConfig.icon}</span>
              {currentConfig.label}
            </span>
            <h1 class="rw-headline">What do you want to investigate?</h1>
            <p class="rw-sub">{currentConfig.description}</p>
          </div>

          <div class="rw-input-wrap rw-input-wrap--hero">
            <textarea
              bind:value={inputValue}
              onkeydown={handleKeydown}
              placeholder={currentConfig.placeholder}
              rows="3"
              disabled={isLoading}
            ></textarea>
            <div class="rw-input-footer">
              <div style="flex:1"></div>
              <button class="rw-submit" onclick={handleSubmit} disabled={isLoading || !inputValue.trim()} aria-label="Submit">
                <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><line x1="5" y1="12" x2="19" y2="12"/><polyline points="12 5 19 12 12 19"/></svg>
              </button>
            </div>
          </div>

          <div class="rw-starters">
            {#each currentConfig.starters as starter}
              <button onclick={() => { inputValue = starter; }}>
                {starter}
              </button>
            {/each}
          </div>
        </div>
      </div>
    {:else}
      <!-- ── Conversation ── -->
      <div class="rw-conversation">
        <div class="rw-thread">
          {#each messages as message (message.id)}
            <div class="rw-msg" class:rw-msg--user={message.role === 'user'} class:rw-msg--ai={message.role === 'assistant'}>
              {#if message.role === 'user'}
                <div class="rw-query">
                  <p>{message.content}</p>
                </div>
              {:else}
                <div class="rw-answer" style="--mode-accent: {currentConfig.accent}; --mode-bg: {currentConfig.accentBg}">
                  {#if message.isStreaming && !message.content}
                    <!-- Loading state with animated stages -->
                    <div class="rw-loading">
                      <div class="rw-loading-indicator">
                        <span class="rw-loading-dot"></span>
                        <span class="rw-loading-dot"></span>
                        <span class="rw-loading-dot"></span>
                      </div>
                      <span class="rw-loading-text">{searchStatus || 'Researching...'}</span>
                    </div>
                  {:else}
                    {#if mode === 'research'}
                      <div class="rw-answer-text">
                        {@html renderMarkdown(extractAnswer(message.content))}
                      </div>
                    {:else}
                      <ModeAnswer
                        content={extractAnswer(message.content)}
                        {mode}
                        accent={currentConfig.accent}
                        accentBg={currentConfig.accentBg}
                      />
                    {/if}
                  {/if}

                  {#if message.isStreaming && message.content}
                    <div class="rw-msg-actions">
                      <button class="rw-action rw-action--stop" onclick={cancelGeneration}>
                        <svg width="12" height="12" viewBox="0 0 24 24" fill="currentColor"><rect x="6" y="6" width="12" height="12" rx="2"/></svg>
                        Stop
                      </button>
                      {#if searchStatus}
                        <span class="rw-status-text">{searchStatus}</span>
                      {/if}
                    </div>
                  {:else if message.isComplete}
                    <div class="rw-msg-actions">
                      <button class="rw-action" onclick={regenerateResponse}>
                        <svg width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2"><path d="M1 4v6h6M23 20v-6h-6"/><path d="M20.49 9A9 9 0 0 0 5.64 5.64L1 10m22 4l-4.64 4.36A9 9 0 0 1 3.51 15"/></svg>
                        Retry
                      </button>
                    </div>
                  {/if}
                </div>
              {/if}
            </div>
          {/each}
        </div>

        <div class="rw-input-dock">
          <div class="rw-input-wrap rw-input-wrap--dock">
            <textarea
              bind:value={inputValue}
              onkeydown={handleKeydown}
              placeholder="Follow up..."
              rows="1"
              disabled={isLoading}
            ></textarea>
            <button class="rw-submit rw-submit--sm" onclick={handleSubmit} disabled={isLoading || !inputValue.trim()} aria-label="Send">
              {#if isLoading}
                <svg width="16" height="16" viewBox="0 0 24 24" class="rw-spin"><circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2.5" fill="none" stroke-dasharray="32" stroke-dashoffset="12"/></svg>
              {:else}
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.5" stroke-linecap="round" stroke-linejoin="round"><line x1="5" y1="12" x2="19" y2="12"/><polyline points="12 5 19 12 12 19"/></svg>
              {/if}
            </button>
          </div>
        </div>
      </div>
    {/if}
    {/if}<!-- end KG panel {:else} block -->
  </div>

  <!-- ── Sources panel (slides in) ── -->
  <aside class="rw-sources" class:rw-sources--visible={showSourcesPanel}>
    <div class="rw-sources-head">
      <span class="rw-sources-title">Sources</span>
      <span class="rw-sources-count">{latestAssistantSources.length}</span>
      {#if primarySourceCount > 0}
        <span class="rw-sources-primary">{primarySourceCount} primary</span>
      {/if}
    </div>
    <div class="rw-sources-list">
      {#each latestAssistantSources as source, i}
        <a href={source.url} target="_blank" rel="noopener" class="rw-source" class:primary={source.is_primary}>
          <span class="rw-source-idx">{i + 1}</span>
          <div class="rw-source-info">
            <span class="rw-source-name">{source.title}</span>
            <div class="rw-source-meta">
              <span class="rw-source-type">{source.source_type}</span>
              <div class="rw-source-bar"><div class="rw-source-fill" style="width:{source.relevance_score}%"></div></div>
              <span class="rw-source-pct">{source.relevance_score}%</span>
            </div>
          </div>
        </a>
      {/each}
    </div>
  </aside>
</div>

<style>
  /* ── Layout shell ── */
  .rw {
    display: flex;
    height: 100%;
    overflow: hidden;
  }

  .rw-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    overflow: hidden;
  }

  /* ── Top bar ── */
  .rw-topbar {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 0 16px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
    gap: 12px;
    height: var(--header-height, 42px);
    background: var(--bg-primary);
  }

  .rw-topbar-modes {
    display: flex;
    gap: 2px;
    overflow-x: auto;
    scrollbar-width: none;
  }
  .rw-topbar-modes::-webkit-scrollbar { display: none; }

  .rw-topbar-right {
    display: flex;
    align-items: center;
    gap: 6px;
    flex-shrink: 0;
    margin-left: auto;
  }

  /* ── Mode pills ── */
  .rw-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 5px 12px;
    border: 1px solid transparent;
    border-radius: 6px;
    background: transparent;
    color: var(--text-muted);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.15s;
    white-space: nowrap;
  }
  .rw-pill-icon {
    font-size: 0.8rem;
    line-height: 1;
  }
  .rw-pill:hover {
    color: var(--text-secondary);
    background: var(--bg-hover);
  }
  .rw-pill.active {
    background: var(--pill-bg, rgba(122, 184, 230, 0.12));
    border-color: color-mix(in srgb, var(--pill-accent, var(--accent-primary)) 30%, transparent);
    color: var(--pill-accent, var(--accent-primary));
    font-weight: 500;
  }

  /* ── Pill divider ── */
  .rw-pill-divider {
    width: 1px;
    height: 18px;
    background: var(--glass-border);
    margin: 0 4px;
    align-self: center;
    flex-shrink: 0;
  }

  /* ── KG panel ── */
  .rw-kg-panel {
    flex: 1;
    overflow: hidden;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  /* ── Actions ── */
  .rw-action {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    padding: 5px 10px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-tertiary);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.12s;
    white-space: nowrap;
  }
  .rw-action:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }
  .rw-action--stop:hover {
    background: rgba(224, 109, 95, 0.15);
    color: var(--accent-danger);
  }

  /* ── Empty state ── */
  .rw-empty {
    flex: 1;
    display: flex;
    align-items: center;
    justify-content: center;
    padding: 24px;
  }

  .rw-empty-inner {
    width: 100%;
    max-width: 640px;
    display: flex;
    flex-direction: column;
    gap: 20px;
  }

  .rw-empty-header {
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  .rw-mode-badge {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    width: fit-content;
    font-size: 0.68rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    padding: 4px 12px;
    border-radius: 4px;
  }
  .rw-mode-icon {
    font-size: 0.85rem;
    line-height: 1;
  }

  .rw-headline {
    font-family: var(--font-serif, Georgia, serif);
    font-size: 1.5rem;
    font-weight: 600;
    line-height: 1.25;
    color: var(--text-primary);
    margin: 0;
  }

  .rw-sub {
    font-size: 0.875rem;
    color: var(--text-tertiary);
    margin: 0;
    line-height: 1.5;
  }

  /* ── Input ── */
  .rw-input-wrap {
    background: var(--bg-secondary);
    border: 1px solid var(--glass-border);
    border-radius: 12px;
    overflow: hidden;
    transition: border-color 0.15s;
  }
  .rw-input-wrap:focus-within {
    border-color: var(--glass-border-hover);
    box-shadow: 0 0 0 1px var(--glass-border-hover);
  }

  .rw-input-wrap textarea {
    width: 100%;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 0.875rem;
    line-height: 1.6;
    resize: none;
    outline: none;
    padding: 14px 16px 8px;
    font-family: inherit;
  }
  .rw-input-wrap textarea::placeholder {
    color: var(--text-muted);
  }

  .rw-input-footer {
    display: flex;
    align-items: center;
    justify-content: flex-end;
    padding: 6px 8px 8px;
    gap: 8px;
  }

  .rw-submit {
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
  .rw-submit:hover:not(:disabled) { background: var(--accent-primary-hover); }
  .rw-submit:disabled { opacity: 0.35; cursor: not-allowed; }
  .rw-submit--sm { width: 32px; height: 32px; }

  /* ── Starters ── */
  .rw-starters {
    display: flex;
    gap: 8px;
    flex-wrap: wrap;
  }
  .rw-starters button {
    padding: 8px 14px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: transparent;
    color: var(--text-secondary);
    font-size: 0.8rem;
    cursor: pointer;
    transition: all 0.12s;
  }
  .rw-starters button:hover {
    border-color: var(--accent-primary);
    color: var(--text-primary);
    background: rgba(122, 184, 230, 0.04);
  }

  /* ── Conversation ── */
  .rw-conversation {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }

  .rw-thread {
    flex: 1;
    overflow-y: auto;
    padding: 20px 0;
  }

  .rw-msg {
    max-width: 760px;
    margin: 0 auto;
    padding: 0 24px;
  }
  .rw-msg + .rw-msg { margin-top: 4px; }

  /* User query */
  .rw-query {
    padding: 12px 0 16px;
    border-bottom: 1px solid var(--border-color-muted);
  }
  .rw-query p {
    font-size: 0.92rem;
    font-weight: 600;
    color: var(--text-primary);
    line-height: 1.5;
    margin: 0;
  }

  /* AI answer */
  .rw-answer {
    padding: 16px 0 24px;
    border-left: 2px solid var(--mode-accent, transparent);
    padding-left: 16px;
    margin-left: -2px;
  }

  .rw-answer-text {
    font-size: 0.875rem;
    line-height: 1.75;
    color: var(--text-secondary);
    animation: rw-fadein 0.3s ease;
  }

  @keyframes rw-fadein {
    from { opacity: 0.4; }
    to { opacity: 1; }
  }

  .rw-answer-text :global(p) { margin: 0 0 12px; }
  .rw-answer-text :global(p:last-child) { margin-bottom: 0; }

  .rw-answer-text :global(ul),
  .rw-answer-text :global(ol) {
    margin: 8px 0;
    padding-left: 20px;
  }
  .rw-answer-text :global(li) {
    margin-bottom: 6px;
    color: var(--text-secondary);
    line-height: 1.65;
  }

  .rw-answer-text :global(strong) {
    color: var(--text-primary);
    font-weight: 600;
  }
  .rw-answer-text :global(em) {
    font-style: italic;
  }
  .rw-answer-text :global(code) {
    font-family: var(--font-mono, monospace);
    font-size: 0.85em;
    padding: 2px 6px;
    border-radius: 4px;
    background: rgba(255, 255, 255, 0.06);
    color: var(--accent-primary);
  }
  .rw-answer-text :global(a) {
    color: var(--accent-primary);
    text-decoration: none;
    border-bottom: 1px solid rgba(122, 184, 230, 0.3);
    transition: border-color 0.12s;
  }
  .rw-answer-text :global(a:hover) {
    border-color: var(--accent-primary);
  }

  .rw-answer-text :global(h3),
  .rw-answer-text :global(h4),
  .rw-answer-text :global(h5) {
    color: var(--text-primary);
    font-weight: 600;
    margin: 20px 0 8px;
    font-size: 0.9rem;
  }
  .rw-answer-text :global(h3) { font-size: 0.95rem; }

  .rw-answer-text :global(table) {
    width: 100%;
    border-collapse: collapse;
    margin: 16px 0;
    font-size: 0.82rem;
  }
  .rw-answer-text :global(th) {
    text-align: left;
    padding: 8px 12px;
    border-bottom: 2px solid var(--glass-border);
    color: var(--text-primary);
    font-weight: 600;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }
  .rw-answer-text :global(td) {
    padding: 8px 12px;
    border-bottom: 1px solid var(--glass-border);
    color: var(--text-secondary);
    vertical-align: top;
  }
  .rw-answer-text :global(tr:last-child td) {
    border-bottom: none;
  }
  .rw-answer-text :global(hr) {
    border: none;
    border-top: 1px solid var(--glass-border);
    margin: 20px 0;
  }
  .rw-answer-text :global(blockquote) {
    border-left: 3px solid var(--glass-border);
    padding-left: 14px;
    margin: 12px 0;
    color: var(--text-tertiary);
    font-style: italic;
  }
  .rw-answer-text :global(th) {
    border-bottom-color: var(--mode-accent, var(--glass-border));
  }

  /* ── Loading state ── */
  .rw-loading {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 8px 0;
  }

  .rw-loading-indicator {
    display: flex;
    gap: 4px;
    align-items: center;
  }

  .rw-loading-dot {
    width: 6px;
    height: 6px;
    border-radius: 50%;
    background: var(--accent-primary);
    animation: rw-pulse 1.4s ease-in-out infinite;
  }
  .rw-loading-dot:nth-child(2) { animation-delay: 0.2s; }
  .rw-loading-dot:nth-child(3) { animation-delay: 0.4s; }

  @keyframes rw-pulse {
    0%, 80%, 100% { opacity: 0.25; transform: scale(0.8); }
    40% { opacity: 1; transform: scale(1); }
  }

  .rw-loading-text {
    font-size: 0.8rem;
    color: var(--text-muted);
    animation: rw-fadein 0.3s ease;
  }

  .rw-status-text {
    font-size: 0.72rem;
    color: var(--text-muted);
  }

  .rw-msg-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 12px;
  }

  /* ── Input dock ── */
  .rw-input-dock {
    padding: 8px 24px 16px;
    max-width: 760px;
    width: 100%;
    margin: 0 auto;
  }

  .rw-input-wrap--dock {
    display: flex;
    align-items: flex-end;
    gap: 6px;
    padding: 4px 6px 4px 0;
    border-radius: 12px;
  }

  .rw-input-wrap--dock textarea {
    padding: 10px 14px;
    font-size: 0.85rem;
    min-height: unset;
  }

  /* ── Sources panel — always in DOM, animated via class ── */
  .rw-sources {
    width: 0;
    opacity: 0;
    border-left: none;
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
    overflow: hidden;
    transition: width 0.35s ease, opacity 0.3s ease 0.1s;
  }

  .rw-sources--visible {
    width: 280px;
    opacity: 1;
    border-left: 1px solid var(--glass-border);
  }

  .rw-sources-head {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 12px 16px;
    border-bottom: 1px solid var(--glass-border);
    flex-shrink: 0;
  }

  .rw-sources-title {
    font-size: 0.72rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-tertiary);
  }

  .rw-sources-count {
    font-size: 0.7rem;
    font-weight: 700;
    color: var(--accent-primary);
    background: rgba(122, 184, 230, 0.12);
    padding: 2px 7px;
    border-radius: 4px;
  }

  .rw-sources-primary {
    font-size: 0.65rem;
    color: var(--provenance-high);
    margin-left: auto;
  }

  .rw-sources-list {
    flex: 1;
    overflow-y: auto;
    padding: 8px;
  }

  .rw-source {
    display: flex;
    gap: 10px;
    padding: 10px;
    border-radius: 8px;
    text-decoration: none;
    transition: background 0.12s;
    align-items: flex-start;
  }
  .rw-source:hover { background: var(--bg-hover); }
  .rw-source + .rw-source { margin-top: 2px; }

  .rw-source-idx {
    width: 22px;
    height: 22px;
    border-radius: 6px;
    background: rgba(122, 184, 230, 0.1);
    color: var(--accent-primary);
    font-size: 0.65rem;
    font-weight: 700;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    margin-top: 1px;
  }
  .rw-source.primary .rw-source-idx {
    background: rgba(63, 185, 80, 0.1);
    color: var(--provenance-high);
  }

  .rw-source-info { flex: 1; min-width: 0; }

  .rw-source-name {
    font-size: 0.78rem;
    color: var(--text-secondary);
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    line-height: 1.3;
  }
  .rw-source:hover .rw-source-name { color: var(--text-primary); }

  .rw-source-meta {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
  }

  .rw-source-type {
    font-size: 0.62rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--text-muted);
    flex-shrink: 0;
  }

  .rw-source-bar {
    flex: 1;
    height: 3px;
    background: rgba(133, 165, 194, 0.12);
    border-radius: 2px;
    overflow: hidden;
  }
  .rw-source-fill {
    height: 100%;
    background: var(--accent-primary);
    border-radius: 2px;
    transition: width 0.4s ease;
  }
  .rw-source.primary .rw-source-fill { background: var(--provenance-high); }

  .rw-source-pct {
    font-size: 0.62rem;
    color: var(--text-muted);
    flex-shrink: 0;
    min-width: 28px;
    text-align: right;
  }

  /* ── Animations ── */
  .rw-spin {
    animation: rw-rotate 1s linear infinite;
  }
  @keyframes rw-rotate {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  /* ── Responsive ── */
  @media (max-width: 1100px) {
    .rw-sources { display: none; }
    .rw-sources--visible { display: none; }
  }

  @media (max-width: 768px) {
    .rw-topbar-modes { display: none; }
  }

  @media (max-width: 640px) {
    .rw-empty { padding: 20px; }
    .rw-headline { font-size: 1.3rem; }
    .rw-starters { flex-direction: column; }
    .rw-msg { padding: 0 16px; }
    .rw-input-dock { padding: 8px 16px 12px; }
  }
</style>
