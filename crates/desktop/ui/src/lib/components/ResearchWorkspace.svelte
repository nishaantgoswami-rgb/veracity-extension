<script lang="ts">
  import type { ResearchMode } from '../api';
  import { deepResearch, streamResearchQuerySSE, type ResearchSource } from '../api';

  interface Props {
    mode: ResearchMode;
    onModeChange: (mode: ResearchMode) => void;
    onPromoteToWorkspace?: (data: { query: string; sources: Array<{ url: string; title: string }> }) => void;
  }

  let { mode, onModeChange, onPromoteToWorkspace }: Props = $props();

  // Research modes
  const modes: ResearchMode[] = ['research', 'deep', 'defluff', 'primary', 'compare', 'corpus'];

  // Messages state
  interface ResearchMessage {
    id: string;
    role: 'user' | 'assistant';
    content: string;
    sources: ResearchSource[];
    created_at: string;
    isStreaming?: boolean;
    isComplete?: boolean;
  }

  let messages: ResearchMessage[] = $state([]);
  let inputValue = $state('');
  let isLoading = $state(false);
  let streamingContent = $state('');
  let cancelled = $state(false);
  let currentController: AbortController | null = $state(null);
  let currentStreamAbort: (() => void) | null = $state(null);

  // Cleanup on unmount to prevent memory leaks during streaming
  $effect(() => {
    return () => { cancelled = true; };
  });

  // Source panel state
  let showSourcePanel = $state(true);
  let latestAssistantSources = $derived((([ ...messages ].reverse().find((message) => message.role === 'assistant')?.sources) ?? []));
  let primarySourceCount = $derived(latestAssistantSources.filter((source) => source.is_primary).length);

  function getModeLabel(m: ResearchMode): string {
    const labels: Record<ResearchMode, string> = {
      research: 'Research',
      deep: 'Deep Research',
      defluff: 'De-Fluff',
      primary: 'Primary Source',
      compare: 'Compare Narratives',
      corpus: 'Corpus',
    };
    return labels[m];
  }

  function getModeDescription(m: ResearchMode): string {
    const descriptions: Record<ResearchMode, string> = {
      research: 'Standard sourced answers for broad questions',
      deep: 'Recursive retrieval, tracing, and synthesis',
      defluff: 'Extract factual assertions from noisy content',
      primary: 'Prioritize origin documents and strongest evidence',
      compare: 'Inspect differing frames and missing support',
      corpus: 'Combine web research with uploads and saved sources',
    };
    return descriptions[m];
  }

  async function handleSubmit() {
    if (!inputValue.trim() || isLoading) return;

    cancelled = false;
    currentController = new AbortController();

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
    streamingContent = '';

    // Create placeholder for assistant response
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
        // Deep research uses the blocking endpoint (no SSE variant yet).
        const result = await deepResearch(userMessage.content);

        // Simulate streaming the answer character-by-character.
        const response = result.answer;
        for (let i = 0; i < response.length; i++) {
          if (cancelled) break;
          await new Promise(r => setTimeout(r, 15));
          streamingContent = response.slice(0, i + 1);
          messages = messages.map((m, idx) =>
            idx === messages.length - 1
              ? { ...m, content: streamingContent }
              : m
          );
        }

        messages = messages.map((m, idx) =>
          idx === messages.length - 1
            ? { ...m, sources: result.sources, isStreaming: false, isComplete: true }
            : m
        );
      } else {
        // Use SSE streaming for all other research modes.
        const { abort, done } = streamResearchQuerySSE(
          { query: userMessage.content, mode },
          {
            onStatus(status) {
              if (cancelled) return;
              streamingContent = status === 'searching' ? 'Searching...' : status;
              messages = messages.map((m, idx) =>
                idx === messages.length - 1
                  ? { ...m, content: streamingContent }
                  : m
              );
            },
            onSources(sources) {
              if (cancelled) return;
              messages = messages.map((m, idx) =>
                idx === messages.length - 1
                  ? { ...m, sources }
                  : m
              );
            },
            onAnswer(answer) {
              if (cancelled) return;
              streamingContent = answer;
              messages = messages.map((m, idx) =>
                idx === messages.length - 1
                  ? { ...m, content: answer }
                  : m
              );
            },
            onDone(result) {
              if (cancelled) return;
              messages = messages.map((m, idx) =>
                idx === messages.length - 1
                  ? { ...m, content: result.answer, sources: result.sources, isStreaming: false, isComplete: true }
                  : m
              );
            },
            onError(error) {
              console.error('Research stream error:', error);
              messages = messages.map((m, idx) =>
                idx === messages.length - 1
                  ? {
                      ...m,
                      content: `Sorry, I encountered an error while researching: ${error}. Make sure Ollama is running for full functionality.`,
                      isStreaming: false,
                      isComplete: true,
                    }
                  : m
              );
            },
          },
        );

        currentStreamAbort = abort;
        await done;
        currentStreamAbort = null;
      }
    } catch (error) {
      console.error('Research failed:', error);
      messages = messages.map((m, idx) =>
        idx === messages.length - 1
          ? {
              ...m,
              content: `Sorry, I encountered an error while researching: ${error instanceof Error ? error.message : 'Unknown error'}. Make sure Ollama is running for full functionality.`,
              isStreaming: false,
              isComplete: true,
            }
          : m
      );
    }

    isLoading = false;
    currentController = null;
    currentStreamAbort = null;
  }

  function cancelGeneration() {
    cancelled = true;
    currentController?.abort();
    currentController = null;
    currentStreamAbort?.();
    currentStreamAbort = null;
    messages = messages.map((m, idx) =>
      idx === messages.length - 1
        ? { ...m, isStreaming: false, isComplete: true }
        : m
    );
    isLoading = false;
  }

  async function regenerateResponse() {
    // Find the last user message
    const lastUserIdx = [...messages].reverse().findIndex(m => m.role === 'user');
    if (lastUserIdx === -1) return;

    const userMessage = [...messages].reverse()[lastUserIdx];
    if (!userMessage) return;

    // Remove the last assistant message
    const lastAssistantIdx = messages.findIndex(m => m.role === 'assistant' && m.isComplete);
    if (lastAssistantIdx !== -1) {
      messages = messages.filter((_, idx) => idx !== lastAssistantIdx);
    }

    // Re-submit
    inputValue = userMessage.content;
    await handleSubmit();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      handleSubmit();
    }
  }

  function clearConversation() {
    messages = [];
    streamingContent = '';
  }

  function promoteToWorkspace() {
    if (!onPromoteToWorkspace || messages.length === 0) return;
    // Find the first user query as the workspace name
    const firstUserMsg = messages.find(m => m.role === 'user');
    const query = firstUserMsg?.content ?? 'Research Session';
    // Collect all unique sources from assistant messages
    const sourceMap = new Map<string, { url: string; title: string }>();
    for (const m of messages) {
      if (m.role === 'assistant') {
        for (const s of m.sources) {
          if (!sourceMap.has(s.url)) {
            sourceMap.set(s.url, { url: s.url, title: s.title });
          }
        }
      }
    }
    onPromoteToWorkspace({ query, sources: [...sourceMap.values()] });
  }

  let canPromote = $derived(messages.length > 0 && messages.some(m => m.role === 'assistant' && m.isComplete));

  // Helper to extract answer from content that may contain thinking/reasoning
  function extractAnswer(content: string): string {
    // Check if content contains thinking section (MiniMax and some other models)
    // Format: "Thinking: ... --- Answer: ..." or "Thinking: ... ---"
    const thinkingMatch = content.match(/Thinking:[\s\S]*?---\s*(.*)/i);
    if (thinkingMatch && thinkingMatch[1]) {
      return thinkingMatch[1].trim();
    }
    return content;
  }

  // Helper to group message lines by type (unordered list, ordered list, or text)
  interface LineGroup {
    type: 'unordered' | 'ordered' | 'text';
    items: string[];
  }

  function groupMessageLines(content: string): LineGroup[] {
    const lines = content.split('\n');
    const groups: LineGroup[] = [];
    let current: LineGroup | null = null;

    for (const line of lines) {
      if (line.startsWith('- ')) {
        if (current?.type !== 'unordered') {
          current = { type: 'unordered', items: [] };
          groups.push(current);
        }
        current.items.push(line.slice(2));
      } else if (/^\d+\./.test(line)) {
        if (current?.type !== 'ordered') {
          current = { type: 'ordered', items: [] };
          groups.push(current);
        }
        current.items.push(line.replace(/^\d+\.\s*/, ''));
      } else {
        if (current?.type !== 'text') {
          current = { type: 'text', items: [] };
          groups.push(current);
        }
        current.items.push(line);
      }
    }
    return groups;
  }
</script>

<div class="research-workspace">
  <!-- Left Sidebar: Mode Selector & Sessions -->
  <aside class="research-sidebar">
    <div class="mode-selector">
      <h3 class="sidebar-title">Investigation Modes</h3>
      <p class="sidebar-copy">Choose how aggressively Veracity should retrieve, clean, and compare evidence.</p>
      <div class="mode-buttons">
        {#each modes as m}
          <button
            class="mode-btn"
            class:active={mode === m}
            onclick={() => onModeChange(m)}
            title={getModeDescription(m)}
          >
            {getModeLabel(m)}
          </button>
        {/each}
      </div>
    </div>

    <div class="sessions-section">
      <div class="section-header">
        <h3 class="sidebar-title">Current Session</h3>
        <button class="icon-btn" aria-label="New Session" title="New Session" onclick={clearConversation}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M12 5v14M5 12h14"/>
          </svg>
        </button>
      </div>
      {#if canPromote && onPromoteToWorkspace}
        <button class="promote-btn" onclick={promoteToWorkspace}>
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M3 7v10a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V9a2 2 0 0 0-2-2h-6l-2-2H5a2 2 0 0 0-2 2z"/>
          </svg>
          Promote to Casefile
        </button>
      {/if}
      <div class="sessions-list">
        {#if messages.length === 0}
          <p class="empty-state">No active session yet. Start with a research question, a claim, or a source to audit.</p>
        {:else}
          <div class="session-item active">
            <span class="session-title">Active Investigation</span>
            <span class="session-mode">{getModeLabel(mode)}</span>
          </div>
        {/if}
      </div>
    </div>
  </aside>

  <!-- Main Canvas: Chat Interface -->
  <main class="research-main">
    <div class="chat-container">
      {#if messages.length === 0}
        <!-- Welcome state -->
        <div class="welcome-state">
          <div class="welcome-card">
            <p class="welcome-kicker">{getModeLabel(mode)}</p>
            <h2>Build an evidence trail, not just an answer</h2>
            <p class="mode-desc">{getModeDescription(mode)}</p>
          </div>
          <div class="suggestions">
            <p>Start with one of these prompts:</p>
            <button onclick={() => { inputValue = 'What are the primary sources about the recent policy change?'; }}>
              "What are the primary sources about the recent policy change?"
            </button>
            <button onclick={() => { inputValue = 'Compare narratives on this topic'; }}>
              "Compare narratives on this topic"
            </button>
            <button onclick={() => { inputValue = 'Extract facts from this article'; }}>
              "Extract facts from this article"
            </button>
          </div>
        </div>
      {:else}
        <!-- Messages -->
        <div class="messages" role="log" aria-live="polite" aria-label="Research conversation" aria-relevant="additions">
          {#each messages as message (message.id)}
            <div class="message" class:user={message.role === 'user'} class:assistant={message.role === 'assistant'}>
              <div class="message-avatar">
                {#if message.role === 'user'}
                  <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
                    <path d="M12 12c2.21 0 4-1.79 4-4s-1.79-4-4-4-4 1.79-4 4 1.79 4 4 4zm0 2c-2.67 0-8 1.34-8 4v2h16v-2c0-2.66-5.33-4-8-4z"/>
                  </svg>
                {:else}
                  <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
                    <path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm-2 15l-5-5 1.41-1.41L10 14.17l7.59-7.59L19 8l-9 9z"/>
                  </svg>
                {/if}
              </div>
              <div class="message-content">
                <div class="message-text">
                  {#each groupMessageLines(extractAnswer(message.content)) as group}
                    {#if group.type === 'unordered'}
                      <ul>
                        {#each group.items as item}<li>{item}</li>{/each}
                      </ul>
                    {:else if group.type === 'ordered'}
                      <ol>
                        {#each group.items as item}<li>{item}</li>{/each}
                      </ol>
                    {:else}
                      {#each group.items as item}{#if item.trim()}<p>{item}</p>{/if}{/each}
                    {/if}
                  {/each}
                </div>
                {#if message.role === 'assistant' && message.sources.length > 0}
                  <div class="message-sources">
                    <span class="sources-label">Sources:</span>
                    {#each message.sources as source}
                      <a href={source.url} target="_blank" rel="noopener" class="source-badge" class:primary={source.is_primary}>
                        {source.title}
                      </a>
                    {/each}
                  </div>
                {/if}
                {#if message.isStreaming}
                  <div class="message-actions">
                    <button class="action-btn cancel-btn" onclick={cancelGeneration}>
                      <svg width="14" height="14" viewBox="0 0 24 24" fill="currentColor">
                        <rect x="6" y="6" width="12" height="12" rx="2"/>
                      </svg>
                      Stop
                    </button>
                    <span class="streaming-indicator">Thinking...</span>
                  </div>
                {:else if message.role === 'assistant' && message.isComplete}
                  <div class="message-actions">
                    <button class="action-btn regenerate-btn" onclick={regenerateResponse}>
                      <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
                        <path d="M1 4v6h6M23 20v-6h-6"/>
                        <path d="M20.49 9A9 9 0 0 0 5.64 5.64L1 10m22 4l-4.64 4.36A9 9 0 0 1 3.51 15"/>
                      </svg>
                      Regenerate
                    </button>
                  </div>
                {/if}
              </div>
            </div>
          {/each}
        </div>
      {/if}

      <!-- Input Area -->
      <div class="input-area">
        <div class="input-container">
          <textarea
            bind:value={inputValue}
            onkeydown={handleKeydown}
            placeholder="Ask a research question..."
            rows="2"
            disabled={isLoading}
          ></textarea>
          <button
            class="send-btn"
            onclick={handleSubmit}
            disabled={isLoading || !inputValue.trim()}
            aria-label={isLoading ? "Sending..." : "Send message"}
          >
            {#if isLoading}
              <svg width="20" height="20" viewBox="0 0 24 24" class="spinning">
                <circle cx="12" cy="12" r="10" stroke="currentColor" stroke-width="2" fill="none" stroke-dasharray="32" stroke-dashoffset="12"/>
              </svg>
            {:else}
              <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
                <path d="M2.01 21L23 12 2.01 3 2 10l15 2-15 2z"/>
              </svg>
            {/if}
          </button>
        </div>
        <p class="input-hint">Press Enter to send, Shift+Enter for new line</p>
      </div>
    </div>
  </main>

  <!-- Right Sidebar: Sources & Evidence -->
  {#if showSourcePanel}
    <aside class="research-panel">
      <div class="panel-header">
        <h3>Sources & Evidence</h3>
        <button class="icon-btn" aria-label="Close source panel" onclick={() => showSourcePanel = false}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M18 6L6 18M6 6l12 12"/>
          </svg>
        </button>
      </div>
      
      <div class="panel-content">
        {#if messages.length > 0}
          <section class="panel-metrics">
            <div class="panel-metric">
              <span class="panel-metric-value">{latestAssistantSources.length}</span>
              <span class="panel-metric-label">sources cited</span>
            </div>
            <div class="panel-metric">
              <span class="panel-metric-value">{primarySourceCount}</span>
              <span class="panel-metric-label">primary sources</span>
            </div>
          </section>
          {#if latestAssistantSources.length > 0}
            <div class="sources-list" aria-live="polite" aria-label="Sources">
              {#each latestAssistantSources as source}
                <div class="source-card" class:primary={source.is_primary}>
                  <div class="source-header">
                    <span class="source-type">{source.source_type}</span>
                    {#if source.is_primary}
                      <span class="primary-badge">Primary</span>
                    {/if}
                  </div>
                  <a href={source.url} target="_blank" class="source-title">{source.title}</a>
                  <div class="source-score">
                    <span>Relevance:</span>
                    <div class="score-bar">
                      <div class="score-fill" style="width: {source.relevance_score}%"></div>
                    </div>
                    <span>{source.relevance_score}%</span>
                  </div>
                </div>
              {/each}
            </div>
          {:else}
            <p class="empty-panel">Ask a question to see sources and evidence here.</p>
          {/if}
        {:else}
          <p class="empty-panel">Sources will appear here as you research.</p>
        {/if}

        <div class="panel-section">
          <h4>Research Context</h4>
          <div class="context-item">
            <span class="context-label">Mode:</span>
            <span class="context-value">{getModeLabel(mode)}</span>
          </div>
          <div class="context-item">
            <span class="context-label">Messages:</span>
            <span class="context-value">{messages.length}</span>
          </div>
        </div>
      </div>
    </aside>
  {/if}
</div>

<style>
  .research-workspace {
    display: flex;
    height: 100%;
    background:
      radial-gradient(circle at top, rgba(122, 184, 230, 0.08), transparent 28%),
      linear-gradient(180deg, #101923 0%, #0f1720 100%);
  }

  /* Left Sidebar */
  .research-sidebar {
    width: 240px;
    background: rgba(18, 29, 40, 0.92);
    border-right: 1px solid var(--glass-border);
    display: flex;
    flex-direction: column;
    padding: 16px;
    gap: 24px;
    flex-shrink: 0;
  }

  .sidebar-title {
    font-size: 0.75rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-tertiary);
    margin: 0 0 12px 0;
  }

  .sidebar-copy {
    margin: -6px 0 14px;
    font-size: 0.82rem;
    line-height: 1.5;
    color: var(--text-secondary);
  }

  .mode-buttons {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .mode-btn {
    padding: 10px 12px;
    border: 1px solid transparent;
    border-radius: 10px;
    background: rgba(255, 255, 255, 0.025);
    color: var(--text-secondary);
    font-size: 0.875rem;
    text-align: left;
    cursor: pointer;
    transition: all 0.15s ease;
  }

  .mode-btn:hover {
    background: rgba(255, 255, 255, 0.05);
    color: var(--text-primary);
  }

  .mode-btn.active {
    background: linear-gradient(135deg, rgba(122, 184, 230, 0.2), rgba(122, 184, 230, 0.08));
    border-color: rgba(122, 184, 230, 0.26);
    color: white;
  }

  .sessions-section {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  .section-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 12px;
  }

  .section-header .sidebar-title {
    margin: 0;
  }

  .icon-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 28px;
    height: 28px;
    border: none;
    border-radius: 6px;
    background: transparent;
    color: var(--text-tertiary);
    cursor: pointer;
    transition: all 0.15s;
  }

  .icon-btn:hover {
    background: var(--bg-tertiary);
    color: var(--text-primary);
  }

  .promote-btn {
    display: flex;
    align-items: center;
    gap: 6px;
    width: 100%;
    padding: 8px 12px;
    margin-bottom: 8px;
    border: 1px solid rgba(227, 177, 91, 0.3);
    border-radius: 8px;
    background: rgba(227, 177, 91, 0.1);
    color: #e3b15b;
    font-size: 0.8rem;
    cursor: pointer;
    transition: all 0.15s;
  }

  .promote-btn:hover {
    background: rgba(227, 177, 91, 0.2);
    border-color: rgba(227, 177, 91, 0.5);
  }

  .sessions-list {
    flex: 1;
    overflow-y: auto;
  }

  .empty-state {
    font-size: 0.8rem;
    color: var(--text-tertiary);
    padding: 8px;
  }

  .session-item {
    display: flex;
    flex-direction: column;
    padding: 10px 12px;
    border-radius: 6px;
    cursor: pointer;
    transition: background 0.15s;
  }

  .session-item:hover {
    background: var(--bg-tertiary);
  }

  .session-item.active {
    background: rgba(88, 166, 255, 0.1);
    border: 1px solid var(--accent-primary);
  }

  .session-title {
    font-size: 0.875rem;
    color: var(--text-primary);
  }

  .session-mode {
    font-size: 0.75rem;
    color: var(--text-tertiary);
  }

  /* Main Chat Area */
  .research-main {
    flex: 1;
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
    overflow: hidden;
  }

  .chat-container {
    flex: 1;
    display: flex;
    flex-direction: column;
    max-width: 920px;
    width: 100%;
    margin: 0 auto;
    padding: 24px;
  }

  .welcome-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    text-align: center;
    gap: 20px;
  }

  .welcome-card {
    max-width: 680px;
    padding: 28px;
    border: 1px solid rgba(122, 184, 230, 0.16);
    border-radius: 24px;
    background:
      linear-gradient(135deg, rgba(122, 184, 230, 0.12), rgba(227, 177, 91, 0.05)),
      rgba(18, 28, 39, 0.96);
    box-shadow: 0 24px 80px rgba(0, 0, 0, 0.18);
  }

  .welcome-kicker {
    margin: 0 0 10px;
    font-size: 0.75rem;
    text-transform: uppercase;
    letter-spacing: 0.14em;
    color: var(--text-tertiary);
  }

  .welcome-state h2 {
    font-size: 2rem;
    font-family: var(--font-serif, Georgia, serif);
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .mode-desc {
    font-size: 0.9rem;
    color: var(--text-secondary);
    margin: 0;
  }

  .suggestions {
    width: 100%;
    max-width: 680px;
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    gap: 10px;
  }

  .suggestions p {
    grid-column: 1 / -1;
    font-size: 0.8rem;
    color: var(--text-tertiary);
    margin: 0 0 8px 0;
  }

  .suggestions button {
    min-height: 100%;
    padding: 14px 16px;
    border: 1px solid rgba(133, 165, 194, 0.16);
    border-radius: 14px;
    background: rgba(18, 28, 39, 0.92);
    color: var(--text-secondary);
    font-size: 0.875rem;
    cursor: pointer;
    transition: all 0.15s;
    text-align: left;
  }

  .suggestions button:hover {
    border-color: var(--accent-primary);
    color: var(--text-primary);
    background: var(--bg-tertiary);
  }

  .messages {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    display: flex;
    flex-direction: column;
    gap: 18px;
    padding-bottom: 16px;
  }

  .message {
    display: flex;
    gap: 12px;
    padding: 18px;
    border-radius: 18px;
    max-height: 70vh;
    overflow-y: auto;
    flex-shrink: 0;
    border: 1px solid rgba(133, 165, 194, 0.1);
  }

  .message.user {
    background: linear-gradient(135deg, rgba(122, 184, 230, 0.16), rgba(122, 184, 230, 0.06));
  }

  .message.assistant {
    background: rgba(18, 29, 40, 0.95);
  }

  .message-avatar {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
  }

  .message.user .message-avatar {
    background: var(--accent-primary);
    color: white;
  }

  .message.assistant .message-avatar {
    background: var(--bg-tertiary);
    color: var(--text-secondary);
  }

  .message-content {
    flex: 1;
    min-width: 0;
  }

  .message-text {
    font-size: 0.9rem;
    line-height: 1.6;
    color: var(--text-primary);
    max-height: 60vh;
    overflow-y: auto;
  }

  .message-text :global(strong) {
    color: var(--text-primary);
  }

  .message-text :global(li) {
    margin-left: 16px;
    color: var(--text-secondary);
  }

  .message-sources {
    margin-top: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
    max-height: 150px;
    overflow-y: auto;
    flex-shrink: 0;
  }

  .sources-label {
    font-size: 0.75rem;
    color: var(--text-tertiary);
  }

  .source-badge {
    font-size: 0.75rem;
    padding: 4px 8px;
    border-radius: 4px;
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    text-decoration: none;
    transition: all 0.15s;
  }

  .source-badge:hover {
    background: var(--accent-primary);
    color: white;
  }

  .source-badge.primary {
    background: rgba(46, 160, 67, 0.2);
    color: #2ea043;
  }

  .streaming-indicator {
    font-size: 0.75rem;
    color: var(--text-tertiary);
    font-style: italic;
    margin-top: 8px;
    display: block;
  }

  .message-actions {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-top: 8px;
  }

  .action-btn {
    display: flex;
    align-items: center;
    gap: 4px;
    padding: 4px 8px;
    border: none;
    border-radius: 4px;
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    font-size: 0.75rem;
    cursor: pointer;
    transition: all 0.15s;
  }

  .action-btn:hover {
    background: var(--accent-primary);
    color: white;
  }

  .cancel-btn:hover {
    background: var(--accent-danger, #dc2626);
  }

  .regenerate-btn:hover {
    background: var(--accent-primary);
  }

  /* Input Area */
  .input-area {
    border-top: 1px solid rgba(133, 165, 194, 0.12);
    padding-top: 18px;
  }

  .input-container {
    display: flex;
    gap: 8px;
    background: rgba(18, 29, 40, 0.96);
    border: 1px solid rgba(133, 165, 194, 0.18);
    border-radius: 18px;
    padding: 10px;
  }

  .input-container textarea {
    flex: 1;
    border: none;
    background: transparent;
    color: var(--text-primary);
    font-size: 0.9rem;
    resize: none;
    outline: none;
    padding: 8px;
    font-family: inherit;
  }

  .input-container textarea::placeholder {
    color: var(--text-tertiary);
  }

  .send-btn {
    width: 40px;
    height: 40px;
    border: none;
    border-radius: 8px;
    background: var(--accent-primary);
    color: white;
    cursor: pointer;
    display: flex;
    align-items: center;
    justify-content: center;
    transition: all 0.15s;
  }

  .send-btn:hover:not(:disabled) {
    background: var(--accent-primary);
  }

  .send-btn:disabled {
    opacity: 0.5;
    cursor: not-allowed;
  }

  .input-hint {
    font-size: 0.75rem;
    color: var(--text-tertiary);
    margin: 8px 0 0 0;
    text-align: center;
  }

  .spinning {
    animation: spin 1s linear infinite;
  }

  @keyframes spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  /* Right Panel */
  .research-panel {
    width: 280px;
    background: rgba(17, 28, 39, 0.94);
    border-left: 1px solid var(--glass-border);
    display: flex;
    flex-direction: column;
    flex-shrink: 0;
  }

  .panel-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: 16px;
    border-bottom: 1px solid var(--glass-border);
  }

  .panel-header h3 {
    font-size: 0.875rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
  }

  .panel-content {
    flex: 1;
    overflow-y: auto;
    padding: 16px;
  }

  .panel-metrics {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 10px;
    margin-bottom: 14px;
  }

  .panel-metric {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.035);
  }

  .panel-metric-value {
    font-size: 1.1rem;
    font-weight: 700;
    color: var(--text-primary);
  }

  .panel-metric-label {
    font-size: 0.7rem;
    letter-spacing: 0.1em;
    text-transform: uppercase;
    color: var(--text-tertiary);
  }

  .empty-panel {
    font-size: 0.8rem;
    color: var(--text-tertiary);
    text-align: center;
    padding: 24px;
  }

  .sources-list {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .source-card {
    padding: 12px;
    border-radius: 12px;
    background: rgba(255, 255, 255, 0.03);
    border: 1px solid var(--glass-border);
  }

  .source-card.primary {
    border-color: rgba(46, 160, 67, 0.3);
  }

  .source-header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 8px;
  }

  .source-type {
    font-size: 0.7rem;
    text-transform: uppercase;
    color: var(--text-tertiary);
  }

  .primary-badge {
    font-size: 0.65rem;
    padding: 2px 6px;
    border-radius: 4px;
    background: rgba(46, 160, 67, 0.2);
    color: #2ea043;
  }

  .source-title {
    font-size: 0.8rem;
    color: var(--accent-primary);
    text-decoration: none;
    display: block;
    margin-bottom: 8px;
  }

  .source-title:hover {
    text-decoration: underline;
  }

  .source-score {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.75rem;
    color: var(--text-tertiary);
  }

  .score-bar {
    flex: 1;
    height: 4px;
    background: var(--glass-border);
    border-radius: 2px;
    overflow: hidden;
  }

  .score-fill {
    height: 100%;
    background: var(--accent-primary);
    border-radius: 2px;
  }

  .panel-section {
    margin-top: 24px;
    padding-top: 16px;
    border-top: 1px solid var(--glass-border);
  }

  .panel-section h4 {
    font-size: 0.75rem;
    font-weight: 600;
    color: var(--text-tertiary);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    margin: 0 0 12px 0;
  }

  .context-item {
    display: flex;
    justify-content: space-between;
    font-size: 0.8rem;
    padding: 6px 0;
  }

  .context-label {
    color: var(--text-tertiary);
  }

  .context-value {
    color: var(--text-secondary);
  }

  @media (max-width: 1200px) {
    .research-panel {
      display: none;
    }
  }

  @media (max-width: 900px) {
    .research-workspace {
      flex-direction: column;
    }

    .research-sidebar {
      width: 100%;
      padding: 14px;
      border-right: none;
      border-bottom: 1px solid var(--glass-border);
    }

    .suggestions {
      grid-template-columns: 1fr;
    }

    .chat-container {
      padding: 16px;
    }
  }
</style>
