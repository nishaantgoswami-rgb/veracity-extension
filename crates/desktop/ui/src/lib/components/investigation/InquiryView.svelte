<script lang="ts">
  import { tick } from 'svelte';
  import type { Inquiry } from '../../types/inquiry';
  import type { InvestigationDepth } from '../../types/investigation';
  import { escalateToResearch, escalateToInvestigation, isInquiryLinked, getLinkedFocus } from '../../actions/escalate';
  import QueryBubble from './QueryBubble.svelte';
  import InlineProgress from './InlineProgress.svelte';
  import ResultMessage from './ResultMessage.svelte';
  import ErrorMessage from './ErrorMessage.svelte';
  import InquiryChatResponse from './InquiryChatResponse.svelte';

  let { inquiry = null, onFollowUp, onAbort, onRetry, onNavigate }: {
    inquiry?: Inquiry | null;
    onFollowUp: (query: string, depth: InvestigationDepth) => void;
    onAbort: (investigationId: string) => void;
    onRetry?: () => void;
    onNavigate?: (id: string, type: 'inquiry' | 'research' | 'investigation') => void;
  } = $props();

  // Track escalation state for double-click prevention
  let isEscalating = $state(false);

  // Track escalation feedback message
  let escalationMessage = $state('');

  // Check if inquiry is already linked to a workspace
  let linkedFocus = $derived(inquiry && isInquiryLinked(inquiry.id) ? getLinkedFocus(inquiry.id) : undefined);

  let scrollContainer: HTMLDivElement;

  $effect(() => {
    if (!inquiry) return;
    // Track both message count and last message update to scroll on new messages AND streaming updates
    const _len = inquiry.messages.length;
    const lastMsg = inquiry.messages[inquiry.messages.length - 1];
    const _trigger = lastMsg?.kind === 'chat' && 'text' in lastMsg ? lastMsg.text.length : _len;
    tick().then(() => {
      if (scrollContainer) {
        scrollContainer.scrollTo({ top: scrollContainer.scrollHeight, behavior: 'smooth' });
      }
    });
  });

  // Handle escalation to Research
  async function handleResearchThis() {
    if (isEscalating || !inquiry) return;
    isEscalating = true;
    try {
      const result = await escalateToResearch(inquiry.id);
      onNavigate?.(result.workspaceId, 'research');
      escalationMessage = 'Research workspace created. Check the sidebar.';
      setTimeout(() => escalationMessage = '', 4000);
    } catch (e) {
      console.error('Failed to escalate to research:', e);
    } finally {
      isEscalating = false;
    }
  }

  // Handle escalation to Investigation
  async function handleInvestigateThis() {
    if (isEscalating || !inquiry) return;
    isEscalating = true;
    try {
      const result = await escalateToInvestigation(inquiry.id);
      onNavigate?.(result.workspaceId, 'investigation');
      escalationMessage = 'Investigation launched. Check the sidebar.';
      setTimeout(() => escalationMessage = '', 4000);
    } catch (e) {
      console.error('Failed to escalate to investigation:', e);
    } finally {
      isEscalating = false;
    }
  }

  // Handle viewing the linked workspace
  function handleViewWorkspace() {
    if (!linkedFocus) return;
    onNavigate?.(linkedFocus.id, linkedFocus.type);
  }

  const starters = [
    { icon: 'M9 5H7a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2V7a2 2 0 0 0-2-2h-2M9 5a2 2 0 0 0 2 2h2a2 2 0 0 0 2-2M9 5a2 2 0 0 1 2-2h2a2 2 0 0 1 2 2', text: 'What is the latest evidence on the safety of ultra-processed foods?', tag: 'Health' },
    { icon: 'M21 21l-6-6m2-5a7 7 0 1 1-14 0 7 7 0 0 1 14 0z', text: 'What are the competing claims about AI regulation in the EU vs US?', tag: 'Policy' },
    { icon: 'M12 8v4l3 3m6-3a9 9 0 1 1-18 0 9 9 0 0 1 18 0z', text: 'What happened with the Boeing whistleblower cases and what evidence exists?', tag: 'Investigation' },
  ];
</script>

<div class="thv" bind:this={scrollContainer}>
  <div class="thv-inner">
    {#if !inquiry || inquiry.messages.length === 0}
      <div class="thv-empty">
        <!-- Grid background -->
        <div class="thv-grid-bg"></div>

        <!-- Scanning line -->
        <div class="thv-scanline"></div>

        <!-- Radial gradient atmosphere -->
        <div class="thv-atmosphere"></div>

        <!-- Central emblem -->
        <div class="thv-emblem-area">
          <!-- Orbital paths -->
          <div class="thv-orbit thv-orbit-1">
            <div class="thv-orbit-dot"></div>
          </div>
          <div class="thv-orbit thv-orbit-2">
            <div class="thv-orbit-dot"></div>
          </div>
          <div class="thv-orbit thv-orbit-3">
            <div class="thv-orbit-dot"></div>
          </div>

          <!-- Core sigil -->
          <div class="thv-sigil">
            <svg width="32" height="32" viewBox="0 0 32 32" fill="none">
              <!-- Outer hexagon -->
              <polygon points="16,2 28,9 28,23 16,30 4,23 4,9" stroke="currentColor" stroke-opacity="0.25" stroke-width="0.8" fill="none"/>
              <!-- Inner crosshair -->
              <line x1="16" y1="8" x2="16" y2="24" stroke="currentColor" stroke-opacity="0.4" stroke-width="0.6"/>
              <line x1="8" y1="16" x2="24" y2="16" stroke="currentColor" stroke-opacity="0.4" stroke-width="0.6"/>
              <!-- Center diamond -->
              <polygon points="16,12 20,16 16,20 12,16" fill="currentColor" fill-opacity="0.15" stroke="var(--accent-primary)" stroke-width="1"/>
              <!-- Pulsing center -->
              <circle cx="16" cy="16" r="2" fill="var(--accent-primary)" opacity="0.9">
                <animate attributeName="r" values="2;3;2" dur="3s" repeatCount="indefinite"/>
                <animate attributeName="opacity" values="0.9;0.4;0.9" dur="3s" repeatCount="indefinite"/>
              </circle>
            </svg>
          </div>
        </div>

        <!-- Title block -->
        <div class="thv-title-block">
          <h1 class="thv-title">VERACITY</h1>
          <div class="thv-separator"></div>
          <p class="thv-tagline">Structural analysis engine</p>
        </div>

        <!-- Capability cards -->
        <div class="thv-capabilities">
          {#each starters as s, i}
            <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_static_element_interactions -->
            <div class="thv-cap" style="--cap-delay: {0.4 + i * 0.1}s" onclick={() => onFollowUp(s.text, 'quick_check')}>
              <div class="thv-cap-icon">
                <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d={s.icon}/></svg>
              </div>
              <div class="thv-cap-content">
                <span class="thv-cap-tag">{s.tag}</span>
                <span class="thv-cap-text">{s.text}</span>
              </div>
              <svg class="thv-cap-arrow" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M5 12h14M12 5l7 7-7 7"/></svg>
            </div>
          {/each}
        </div>

        <!-- System status line -->
        <div class="thv-status">
          <span class="thv-status-dot"></span>
          <span class="thv-status-text">Ready</span>
          <span class="thv-status-sep">/</span>
          <span class="thv-status-hint"><kbd>Enter</kbd> to investigate</span>
        </div>
      </div>
    {:else}
      {#if escalationMessage}
        <div class="escalation-toast">
          {escalationMessage}
        </div>
      {/if}
      <div class="thv-messages">
        {#each inquiry.messages as msg (msg.id)}
          <div class="thv-msg-wrapper">
            {#if msg.kind === 'query'}
              <QueryBubble message={msg} />
            {:else if msg.kind === 'progress'}
              <InlineProgress message={msg} onAbort={() => onAbort(msg.investigationId)} />
            {:else if msg.kind === 'result'}
              <ResultMessage message={msg} onFollowUp={(q) => onFollowUp(q, 'investigation')} />
            {:else if msg.kind === 'error'}
              <ErrorMessage message={msg} onRetry={onRetry} />
            {:else if msg.kind === 'chat' && (msg.text || msg.isStreaming)}
              <InquiryChatResponse
                message={msg}
                onResearchThis={linkedFocus ? undefined : handleResearchThis}
                onInvestigateThis={linkedFocus ? undefined : handleInvestigateThis}
                onViewWorkspace={linkedFocus ? handleViewWorkspace : undefined}
              />
            {/if}
          </div>
        {/each}
      </div>
    {/if}

    {#if inquiry && inquiry.queue.length > 0}
      <div class="thv-queue">
        <span class="thv-queue-label">Queued</span>
        <div class="thv-queue-pills">
          {#each inquiry.queue as item, i}
            <span class="thv-queue-pill">
              <span class="thv-queue-num">{i + 1}</span>
              {item.query}
            </span>
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>

<style>
  .thv {
    flex: 1;
    min-height: 0;
    overflow-y: auto;
    scrollbar-width: thin;
    scrollbar-color: var(--scrollbar-thumb) transparent;
  }

  .thv::-webkit-scrollbar { width: 4px; }
  .thv::-webkit-scrollbar-track { background: transparent; }
  .thv::-webkit-scrollbar-thumb { background: var(--scrollbar-thumb); border-radius: 2px; }

  .thv-inner {
    max-width: 800px;
    margin: 0 auto;
    padding: 12px 24px 32px;
    min-height: 100%;
    display: flex;
    flex-direction: column;
  }

  /* ══════════════════════════════
     EMPTY STATE — Command Console
     ══════════════════════════════ */
  .thv-empty {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 32px;
    position: relative;
    padding: 40px 0;
    overflow: hidden;
  }

  /* ── Grid background ── */
  .thv-grid-bg {
    position: absolute;
    inset: 0;
    background-image:
      linear-gradient(var(--glass-border-light) 1px, transparent 1px),
      linear-gradient(90deg, var(--glass-border-light) 1px, transparent 1px);
    background-size: 48px 48px;
    mask-image: radial-gradient(ellipse 60% 50% at 50% 45%, black 20%, transparent 70%);
    -webkit-mask-image: radial-gradient(ellipse 60% 50% at 50% 45%, black 20%, transparent 70%);
    pointer-events: none;
  }

  /* ── Horizontal scan line ── */
  .thv-scanline {
    position: absolute;
    left: 0;
    right: 0;
    height: 1px;
    background: linear-gradient(90deg, transparent, var(--glass-border-glow) 30%, var(--glass-border-hover) 50%, var(--glass-border-glow) 70%, transparent);
    animation: thv-scan 8s linear infinite;
    pointer-events: none;
  }

  @keyframes thv-scan {
    0% { top: 10%; opacity: 0; }
    5% { opacity: 1; }
    95% { opacity: 1; }
    100% { top: 90%; opacity: 0; }
  }

  /* ── Atmosphere radial ── */
  .thv-atmosphere {
    position: absolute;
    top: 35%;
    left: 50%;
    width: 600px;
    height: 400px;
    transform: translate(-50%, -50%);
    background: radial-gradient(
      ellipse at center,
      var(--glass-glow) 0%,
      var(--glass-border-light) 35%,
      transparent 65%
    );
    pointer-events: none;
    animation: thv-breathe 7s ease-in-out infinite;
  }

  @keyframes thv-breathe {
    0%, 100% { opacity: 0.6; }
    50% { opacity: 1; }
  }

  /* ── Emblem area ── */
  .thv-emblem-area {
    position: relative;
    width: 120px;
    height: 120px;
    z-index: 1;
  }

  /* ── Orbits ── */
  .thv-orbit {
    position: absolute;
    border-radius: 50%;
    border: 1px solid transparent;
  }

  .thv-orbit-1 {
    inset: 10px;
    border-color: var(--glass-border-glow);
    animation: thv-spin 16s linear infinite;
  }

  .thv-orbit-2 {
    inset: -4px;
    border-color: var(--glass-border-light);
    border-style: dashed;
    animation: thv-spin 28s linear infinite reverse;
  }

  .thv-orbit-3 {
    inset: -20px;
    border-color: var(--glass-glow);
    animation: thv-spin 40s linear infinite;
  }

  @keyframes thv-spin {
    from { transform: rotate(0deg); }
    to { transform: rotate(360deg); }
  }

  .thv-orbit-dot {
    position: absolute;
    top: -2px;
    left: 50%;
    width: 4px;
    height: 4px;
    border-radius: 50%;
    background: var(--accent-primary);
    transform: translateX(-50%);
    opacity: 0.7;
  }

  .thv-orbit-1 .thv-orbit-dot { opacity: 0.9; width: 5px; height: 5px; box-shadow: 0 0 6px var(--glass-border-hover); }
  .thv-orbit-2 .thv-orbit-dot { opacity: 0.5; }
  .thv-orbit-3 .thv-orbit-dot { opacity: 0.3; width: 3px; height: 3px; }

  /* ── Central sigil ── */
  .thv-sigil {
    position: absolute;
    inset: 0;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  /* ── Title block ── */
  .thv-title-block {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 10px;
    z-index: 1;
    opacity: 0;
    animation: thv-reveal 0.8s ease-out 0.15s forwards;
  }

  .thv-title {
    font-family: var(--font-serif);
    font-size: 1.6rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0;
    letter-spacing: 0.22em;
    text-transform: uppercase;
  }

  .thv-separator {
    width: 48px;
    height: 1px;
    background: linear-gradient(90deg, transparent, var(--accent-primary), transparent);
    opacity: 0.5;
  }

  .thv-tagline {
    font-size: 0.72rem;
    color: var(--text-muted);
    margin: 0;
    letter-spacing: 0.12em;
    text-transform: uppercase;
    font-weight: 500;
  }

  @keyframes thv-reveal {
    from { opacity: 0; transform: translateY(10px); }
    to { opacity: 1; transform: translateY(0); }
  }

  /* ── Capability cards ── */
  .thv-capabilities {
    display: flex;
    flex-direction: column;
    gap: 4px;
    width: 100%;
    max-width: 480px;
    z-index: 1;
  }

  .thv-cap {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 10px 14px;
    border: 1px solid var(--glass-border-light);
    border-radius: 8px;
    background: var(--glass-border-light);
    cursor: pointer;
    transition: all 0.2s ease;
    opacity: 0;
    animation: thv-reveal 0.5s ease-out forwards;
    animation-delay: var(--cap-delay);
  }

  .thv-cap:hover {
    border-color: var(--glass-border-hover);
    background: var(--glass-border-light);
  }

  .thv-cap:hover .thv-cap-arrow {
    opacity: 1;
    transform: translateX(2px);
  }

  .thv-cap:hover .thv-cap-icon {
    background: var(--glass-border-glow);
    border-color: var(--border-focus);
  }

  .thv-cap-icon {
    flex-shrink: 0;
    width: 30px;
    height: 30px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 6px;
    background: var(--glass-border-light);
    border: 1px solid var(--glass-border);
    color: var(--accent-primary);
    transition: all 0.2s;
  }

  .thv-cap-content {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .thv-cap-tag {
    font-size: 0.55rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.1em;
    color: var(--accent-primary);
    opacity: 0.7;
  }

  .thv-cap-text {
    font-size: 0.78rem;
    color: var(--text-secondary);
    line-height: 1.35;
  }

  .thv-cap:hover .thv-cap-text {
    color: var(--text-primary);
  }

  .thv-cap-arrow {
    flex-shrink: 0;
    color: var(--accent-primary);
    opacity: 0;
    transition: all 0.2s;
  }

  /* ── Status line ── */
  .thv-status {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 0.65rem;
    color: var(--text-muted);
    z-index: 1;
    opacity: 0;
    animation: thv-reveal 0.5s ease-out 0.75s forwards;
  }

  .thv-status-dot {
    width: 5px;
    height: 5px;
    border-radius: 50%;
    background: var(--accent-success);
    box-shadow: 0 0 4px color-mix(in srgb, var(--accent-success) 50%, transparent);
    animation: thv-status-pulse 2.5s ease-in-out infinite;
  }

  @keyframes thv-status-pulse {
    0%, 100% { opacity: 1; }
    50% { opacity: 0.4; }
  }

  .thv-status-text {
    font-weight: 600;
    color: var(--accent-success);
    text-transform: uppercase;
    letter-spacing: 0.06em;
  }

  .thv-status-sep {
    opacity: 0.3;
  }

  .thv-status-hint {
    letter-spacing: 0.03em;
  }

  .thv-status kbd {
    display: inline-block;
    padding: 0px 4px;
    border-radius: 3px;
    border: 1px solid var(--glass-border);
    background: var(--bg-tertiary);
    font-family: inherit;
    font-size: 0.6rem;
  }

  /* ══════════════════════════════
     MESSAGES
     ══════════════════════════════ */
  .thv-messages {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .escalation-toast {
    text-align: center;
    padding: 8px 16px;
    font-size: 13px;
    color: var(--accent-primary);
    background: color-mix(in srgb, var(--accent-primary) 10%, transparent);
    border-radius: 6px;
    margin-bottom: 8px;
  }

  .thv-msg-wrapper {
    width: 100%;
    animation: thv-msg-in 0.45s cubic-bezier(0.22, 1, 0.36, 1);
  }

  @keyframes thv-msg-in {
    from { opacity: 0; transform: translateY(6px); }
    to { opacity: 1; transform: translateY(0); }
  }

  /* ── Queue ── */
  .thv-queue {
    margin-top: 16px;
    padding: 10px 12px;
    border: 1px solid var(--glass-border);
    border-radius: 8px;
    background: var(--bg-tertiary);
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .thv-queue-label {
    font-size: 0.6rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.08em;
    color: var(--text-muted);
  }

  .thv-queue-pills {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
  }

  .thv-queue-pill {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    font-size: 0.72rem;
    color: var(--text-secondary);
    background: var(--bg-primary);
    border: 1px solid var(--glass-border);
    border-radius: 16px;
    padding: 3px 8px 3px 4px;
    max-width: 300px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .thv-queue-num {
    display: flex;
    align-items: center;
    justify-content: center;
    width: 16px;
    height: 16px;
    border-radius: 50%;
    background: var(--accent-primary);
    color: var(--bg-primary);
    font-size: 0.55rem;
    font-weight: 800;
    flex-shrink: 0;
  }

  @media (max-width: 768px) {
    .thv-inner { padding: 16px 14px 28px; }
    .thv-title { font-size: 1.2rem; letter-spacing: 0.18em; }
    .thv-emblem-area { width: 90px; height: 90px; }
    .thv-orbit-3 { inset: -12px; }
    .thv-capabilities { max-width: 100%; }
  }
</style>
