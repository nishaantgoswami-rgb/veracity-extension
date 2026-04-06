<script lang="ts">
  import type { KgNode, KgEdge } from '../../types/focus';
  import {
    fetchQuestions,
    createQuestion,
    updateQuestion,
    deleteQuestion,
    linkEvidence,
    unlinkEvidence,
    type ResearchQuestion,
  } from '../../api/questions';

  let {
    focusId,
    nodes,
    edges,
    onSelectNode,
  }: {
    focusId: string;
    nodes: KgNode[];
    edges: KgEdge[];
    onSelectNode?: (id: string) => void;
  } = $props();

  // ── State ──
  let questions = $state<ResearchQuestion[]>([]);
  let newQuestionText = $state('');
  let loading = $state(true);
  let editingId = $state<string | null>(null);
  let editText = $state('');
  let linkDropdownId = $state<string | null>(null);

  // Close link dropdown on outside click
  $effect(() => {
    if (!linkDropdownId) return;
    function handleClick(e: MouseEvent) {
      const target = e.target as HTMLElement;
      if (!target.closest('.rd-link-dropdown') && !target.closest('.rd-link-btn')) {
        linkDropdownId = null;
      }
    }
    document.addEventListener('click', handleClick, true);
    return () => document.removeEventListener('click', handleClick, true);
  });

  // ── Helpers ──

  /** Strip markdown bold markers and trailing ellipsis. */
  function cleanLabel(label: string): string {
    return label.replace(/\*\*/g, '').replace(/\s*\.\.\.$/, '');
  }

  /** Extract hostname from a URL string. */
  function extractDomain(text: string): string {
    try {
      return text.startsWith('http') ? new URL(text).hostname.replace(/^www\./, '') : '';
    } catch { return ''; }
  }

  /** Confidence score to dot color. */
  function confidenceColor(score: number): string {
    if (score >= 0.8) return 'var(--accent-success, #4caf50)';
    if (score >= 0.5) return 'var(--accent-primary, #64b5f6)';
    if (score >= 0.3) return 'var(--accent-warning, #e6a020)';
    return 'var(--text-muted)';
  }

  const STATUS_CYCLE: ResearchQuestion['status'][] = ['open', 'answered', 'parked'];

  function nextStatus(current: ResearchQuestion['status']): ResearchQuestion['status'] {
    const idx = STATUS_CYCLE.indexOf(current);
    return STATUS_CYCLE[(idx + 1) % STATUS_CYCLE.length];
  }

  // ── Derived data ──

  let sources = $derived(nodes.filter(n => n.node_type === 'source'));
  let evidenceNodes = $derived(nodes.filter(n => n.node_type !== 'source'));

  /** Set of all node IDs linked to any question. */
  let linkedNodeIds = $derived.by(() => {
    const ids = new Set<string>();
    for (const q of questions) {
      for (const ev of q.evidence) ids.add(ev.node_id);
    }
    return ids;
  });

  /** Nodes NOT linked to any question (orphaned evidence). */
  let unlinkedNodes = $derived(evidenceNodes.filter(n => !linkedNodeIds.has(n.id)));

  /** claim->source lookup via edges (O(E) with O(1) lookups). */
  let claimSourceMap = $derived.by(() => {
    const sourceMap = new Map<string, KgNode>();
    for (const s of sources) sourceMap.set(s.id, s);
    const map = new Map<string, KgNode[]>();
    for (const edge of edges) {
      let claimId: string | null = null;
      let sourceId: string | null = null;
      if (sourceMap.has(edge.to_node_id) && !sourceMap.has(edge.from_node_id)) {
        claimId = edge.from_node_id; sourceId = edge.to_node_id;
      } else if (sourceMap.has(edge.from_node_id) && !sourceMap.has(edge.to_node_id)) {
        claimId = edge.to_node_id; sourceId = edge.from_node_id;
      }
      if (claimId && sourceId) {
        const src = sourceMap.get(sourceId)!;
        if (!map.has(claimId)) map.set(claimId, []);
        const arr = map.get(claimId)!;
        if (!arr.some(s => s.id === src.id)) arr.push(src);
      }
    }
    return map;
  });

  /** Node lookup by id. */
  let nodeMap = $derived.by(() => {
    const m = new Map<string, KgNode>();
    for (const n of nodes) m.set(n.id, n);
    return m;
  });

  // ── Stats ──
  let totalEvidence = $derived(questions.reduce((s, q) => s + q.evidence.length, 0));
  let gapCount = $derived(questions.filter(q => q.status === 'open' && q.evidence.length === 0).length);

  // ── Lifecycle ──

  $effect(() => {
    const id = focusId; // track dependency synchronously
    loadQuestions(id);
  });

  async function loadQuestions(id: string) {
    questions = []; // clear stale data from previous focus
    loading = true;
    try {
      questions = await fetchQuestions(id);
    } catch (e) {
      console.error('Failed to load questions:', e);
      questions = [];
    } finally {
      loading = false;
    }
  }

  // ── Actions ──

  async function handleAddQuestion() {
    const text = newQuestionText.trim();
    if (!text) return;
    const position = questions.length;
    // Optimistic: add placeholder
    const optimistic: ResearchQuestion = {
      id: `temp-${Date.now()}-${Math.random().toString(36).slice(2, 8)}`,
      focus_id: focusId,
      question: text,
      position,
      status: 'open',
      created_at: new Date().toISOString(),
      updated_at: new Date().toISOString(),
      evidence: [],
    };
    questions = [...questions, optimistic];
    newQuestionText = '';
    try {
      const created = await createQuestion(focusId, text, position);
      questions = questions.map(q => q.id === optimistic.id ? created : q);
    } catch (e) {
      console.error('Failed to create question:', e);
      questions = questions.filter(q => q.id !== optimistic.id);
    }
  }

  async function handleDeleteQuestion(qId: string) {
    if (!confirm('Delete this research question?')) return;
    const prev = questions;
    questions = questions.filter(q => q.id !== qId);
    try {
      await deleteQuestion(focusId, qId);
    } catch (e) {
      console.error('Failed to delete question:', e);
      questions = prev;
    }
  }

  async function handleCycleStatus(q: ResearchQuestion) {
    const next = nextStatus(q.status);
    const prev = q.status;
    questions = questions.map(x => x.id === q.id ? { ...x, status: next } : x);
    try {
      await updateQuestion(focusId, q.id, { status: next });
    } catch (e) {
      console.error('Failed to update status:', e);
      questions = questions.map(x => x.id === q.id ? { ...x, status: prev } : x);
    }
  }

  function startEdit(q: ResearchQuestion) {
    editingId = q.id;
    editText = q.question;
  }

  async function commitEdit(qId: string) {
    const text = editText.trim();
    if (!text) { editingId = null; return; }
    const prev = questions.find(q => q.id === qId)?.question ?? '';
    questions = questions.map(q => q.id === qId ? { ...q, question: text } : q);
    editingId = null;
    try {
      await updateQuestion(focusId, qId, { question: text });
    } catch (e) {
      console.error('Failed to update question:', e);
      questions = questions.map(q => q.id === qId ? { ...q, question: prev } : q);
    }
  }

  function handleEditKeydown(e: KeyboardEvent, qId: string) {
    if (e.key === 'Enter') { e.preventDefault(); commitEdit(qId); }
    if (e.key === 'Escape') { editingId = null; }
  }

  async function handleLinkNode(qId: string, nodeId: string) {
    linkDropdownId = null;
    // Optimistic
    questions = questions.map(q => {
      if (q.id !== qId) return q;
      return { ...q, evidence: [...q.evidence, { node_id: nodeId, relevance: 'relevant' as const, linked_at: new Date().toISOString() }] };
    });
    try {
      await linkEvidence(focusId, qId, nodeId);
    } catch (e) {
      console.error('Failed to link evidence:', e);
      questions = questions.map(q => {
        if (q.id !== qId) return q;
        return { ...q, evidence: q.evidence.filter(ev => ev.node_id !== nodeId) };
      });
    }
  }

  async function handleUnlinkNode(qId: string, nodeId: string) {
    const prev = questions.find(q => q.id === qId)?.evidence ?? [];
    questions = questions.map(q => {
      if (q.id !== qId) return q;
      return { ...q, evidence: q.evidence.filter(ev => ev.node_id !== nodeId) };
    });
    try {
      await unlinkEvidence(focusId, qId, nodeId);
    } catch (e) {
      console.error('Failed to unlink evidence:', e);
      questions = questions.map(q => {
        if (q.id !== qId) return q;
        return { ...q, evidence: prev };
      });
    }
  }

  /** Nodes available to link for a given question (not already linked, not a source). */
  function availableNodes(q: ResearchQuestion): KgNode[] {
    const linked = new Set(q.evidence.map(ev => ev.node_id));
    return evidenceNodes.filter(n => !linked.has(n.id));
  }
</script>

<div class="rd">
  {#if loading}
    <div class="rd-loading">Loading questions...</div>
  {:else if questions.length === 0 && nodes.length === 0}
    <!-- Full empty state -->
    <div class="rd-empty">
      <p class="rd-empty-title">No research yet</p>
      <p class="rd-empty-sub">Add a question to begin structuring your research, or run an inquiry to populate evidence.</p>
      <div class="rd-add">
        <input
          type="text"
          class="rd-add-input"
          placeholder="What do you want to find out?"
          bind:value={newQuestionText}
          onkeydown={(e) => { if (e.key === 'Enter') handleAddQuestion(); }}
        />
        <button class="rd-add-btn" onclick={handleAddQuestion} disabled={!newQuestionText.trim()}>Add</button>
      </div>
    </div>
  {:else}
    <!-- Stats bar -->
    <div class="rd-stats">
      <div class="rd-stat">
        <span class="rd-stat-val">{questions.length}</span>
        <span class="rd-stat-lbl">questions</span>
      </div>
      <div class="rd-stat">
        <span class="rd-stat-val">{totalEvidence}</span>
        <span class="rd-stat-lbl">evidence</span>
      </div>
      <div class="rd-stat">
        <span class="rd-stat-val">{sources.length}</span>
        <span class="rd-stat-lbl">sources</span>
      </div>
      {#if gapCount > 0}
        <div class="rd-stat rd-stat--gap">
          <span class="rd-stat-val">{gapCount}</span>
          <span class="rd-stat-lbl">gaps</span>
        </div>
      {/if}
    </div>

    <!-- Add question input -->
    <div class="rd-add">
      <input
        type="text"
        class="rd-add-input"
        placeholder="Add a research question..."
        bind:value={newQuestionText}
        onkeydown={(e) => { if (e.key === 'Enter') handleAddQuestion(); }}
      />
      <button class="rd-add-btn" onclick={handleAddQuestion} disabled={!newQuestionText.trim()}>Add</button>
    </div>

    <!-- Questions list -->
    <div class="rd-questions">
      {#each questions as q (q.id)}
        <section class="rd-question">
          <!-- Header -->
          <div class="rd-q-header">
            {#if editingId === q.id}
              <input
                type="text"
                class="rd-q-edit-input"
                bind:value={editText}
                onblur={() => commitEdit(q.id)}
                onkeydown={(e) => handleEditKeydown(e, q.id)}
              />
            {:else}
              <button class="rd-q-text" onclick={() => startEdit(q)}>
                {q.question}
              </button>
            {/if}
            <button
              class="rd-q-status rd-q-status--{q.status}"
              onclick={() => handleCycleStatus(q)}
              title="Click to cycle status"
            >{q.status}</button>
            <button class="rd-q-delete" onclick={() => handleDeleteQuestion(q.id)} title="Delete question">x</button>
          </div>

          <!-- Evidence items -->
          {#if q.evidence.length > 0}
            <ul class="rd-evidence">
              {#each q.evidence as ev (ev.node_id)}
                {@const node = nodeMap.get(ev.node_id)}
                {#if node}
                  <li class="rd-ev-item">
                    <span
                      class="rd-ev-dot"
                      style="background: {confidenceColor(node.confidence_score)}"
                      title="Confidence: {Math.round(node.confidence_score * 100)}%"
                    ></span>
                    <button class="rd-ev-text" onclick={() => onSelectNode?.(node.id)}>
                      {cleanLabel(node.label)}
                    </button>
                    {#if claimSourceMap.has(node.id)}
                      <span class="rd-ev-sources">
                        {#each claimSourceMap.get(node.id)! as src}
                          <a
                            href={src.display_name?.startsWith('http') ? src.display_name : '#'}
                            target="_blank"
                            rel="noopener noreferrer"
                            class="rd-source-chip"
                            title={cleanLabel(src.label)}
                          >{extractDomain(src.display_name || '') || cleanLabel(src.label).slice(0, 24)}</a>
                        {/each}
                      </span>
                    {/if}
                    <button class="rd-ev-unlink" onclick={() => handleUnlinkNode(q.id, ev.node_id)} title="Unlink evidence">-</button>
                  </li>
                {/if}
              {/each}
            </ul>
          {:else}
            <p class="rd-ev-empty">No evidence linked. Use the button below to attach findings.</p>
          {/if}

          <!-- Link evidence button + dropdown -->
          <div class="rd-link-wrap">
            <button class="rd-link-btn" onclick={() => linkDropdownId = linkDropdownId === q.id ? null : q.id}>
              + Link evidence
            </button>
            {#if linkDropdownId === q.id}
              {@const available = availableNodes(q)}
              <div class="rd-link-dropdown">
                {#if available.length === 0}
                  <p class="rd-link-none">No unlinked nodes available.</p>
                {:else}
                  {#each available.slice(0, 20) as n (n.id)}
                    <button class="rd-link-option" onclick={() => handleLinkNode(q.id, n.id)}>
                      <span class="rd-link-type">{n.node_type}</span>
                      {cleanLabel(n.label).slice(0, 80)}
                    </button>
                  {/each}
                  {#if available.length > 20}
                    <p class="rd-link-more">+{available.length - 20} more nodes</p>
                  {/if}
                {/if}
              </div>
            {/if}
          </div>
        </section>
      {/each}
    </div>

    <!-- Unlinked evidence -->
    {#if unlinkedNodes.length > 0}
      <section class="rd-unlinked">
        <h3 class="rd-section-header">Unlinked Evidence <span class="rd-section-count">{unlinkedNodes.length}</span></h3>
        <ul class="rd-evidence">
          {#each unlinkedNodes as n (n.id)}
            <li class="rd-ev-item rd-ev-item--orphan">
              <span
                class="rd-ev-dot"
                style="background: {confidenceColor(n.confidence_score)}"
              ></span>
              <button class="rd-ev-text" onclick={() => onSelectNode?.(n.id)}>
                {cleanLabel(n.label)}
              </button>
              <span class="rd-ev-type">{n.node_type}</span>
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <!-- Sources -->
    {#if sources.length > 0}
      <section class="rd-sources">
        <h3 class="rd-section-header">Sources</h3>
        <div class="rd-source-list">
          {#each sources as src, i (src.id)}
            <a
              href={src.display_name?.startsWith('http') ? src.display_name : '#'}
              target="_blank"
              rel="noopener noreferrer"
              class="rd-source-pill"
              title={cleanLabel(src.label)}
            >
              <span class="rd-pill-num">{i + 1}</span>
              <span class="rd-pill-label">{cleanLabel(src.label).slice(0, 60)}</span>
            </a>
          {/each}
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  .rd {
    padding: 24px 32px;
    max-width: 800px;
    overflow-y: auto;
    height: 100%;
  }

  /* ── Loading / Empty ── */
  .rd-loading {
    text-align: center;
    padding: 60px 20px;
    color: var(--text-muted);
    font-size: 0.85rem;
  }

  .rd-empty {
    text-align: center;
    padding: 60px 20px;
  }

  .rd-empty-title {
    font-size: 1rem;
    font-weight: 600;
    color: var(--text-primary);
    margin: 0 0 6px;
  }

  .rd-empty-sub {
    font-size: 0.8rem;
    color: var(--text-muted);
    margin: 0 0 24px;
  }

  /* ── Stats ── */
  .rd-stats {
    display: flex;
    gap: 20px;
    margin-bottom: 20px;
    padding-bottom: 16px;
    border-bottom: 1px solid var(--glass-border, rgba(255,255,255,0.06));
  }

  .rd-stat {
    display: flex;
    align-items: baseline;
    gap: 5px;
  }

  .rd-stat-val {
    font-size: 1.4rem;
    font-weight: 700;
    color: var(--text-primary);
    font-variant-numeric: tabular-nums;
  }

  .rd-stat-lbl {
    font-size: 0.7rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .rd-stat--gap .rd-stat-val {
    color: var(--accent-warning, #e6a020);
  }

  /* ── Add question ── */
  .rd-add {
    display: flex;
    gap: 8px;
    margin-bottom: 24px;
  }

  .rd-add-input {
    flex: 1;
    background: var(--bg-tertiary, #1e1e1e);
    border: 1px solid var(--glass-border, rgba(255,255,255,0.06));
    border-radius: 8px;
    padding: 10px 14px;
    color: var(--text-primary);
    font-size: 0.85rem;
    outline: none;
    transition: border-color 0.15s;
  }

  .rd-add-input::placeholder {
    color: var(--text-muted);
  }

  .rd-add-input:focus {
    border-color: var(--accent-primary, #64b5f6);
  }

  .rd-add-btn {
    padding: 10px 18px;
    border: none;
    border-radius: 8px;
    background: var(--accent-primary, #64b5f6);
    color: #000;
    font-size: 0.8rem;
    font-weight: 600;
    cursor: pointer;
    transition: opacity 0.12s;
  }

  .rd-add-btn:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .rd-add-btn:not(:disabled):hover {
    opacity: 0.85;
  }

  /* ── Questions list ── */
  .rd-questions {
    display: flex;
    flex-direction: column;
    gap: 16px;
    margin-bottom: 28px;
  }

  .rd-question {
    border: 1px solid var(--glass-border, rgba(255,255,255,0.06));
    border-radius: 10px;
    padding: 14px 16px;
    background: var(--bg-tertiary, #1e1e1e);
  }

  /* ── Question header ── */
  .rd-q-header {
    display: flex;
    align-items: center;
    gap: 8px;
    margin-bottom: 10px;
  }

  .rd-q-text {
    flex: 1;
    background: none;
    border: none;
    padding: 0;
    font: inherit;
    font-size: 0.88rem;
    font-weight: 600;
    color: var(--text-primary);
    cursor: text;
    text-align: left;
    line-height: 1.4;
  }

  .rd-q-text:hover {
    color: var(--accent-primary, #64b5f6);
  }

  .rd-q-edit-input {
    flex: 1;
    background: var(--bg-tertiary, #1e1e1e);
    border: 1px solid var(--accent-primary, #64b5f6);
    border-radius: 6px;
    padding: 4px 8px;
    color: var(--text-primary);
    font-size: 0.88rem;
    font-weight: 600;
    outline: none;
  }

  .rd-q-status {
    font-size: 0.6rem;
    font-weight: 600;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    padding: 2px 8px;
    border-radius: 10px;
    border: 1px solid var(--glass-border, rgba(255,255,255,0.06));
    background: transparent;
    color: var(--text-muted);
    cursor: pointer;
    white-space: nowrap;
    transition: background 0.12s, color 0.12s, border-color 0.12s;
  }

  .rd-q-status:hover {
    border-color: var(--text-muted);
  }

  .rd-q-status--answered {
    color: var(--accent-success, #4caf50);
    border-color: color-mix(in srgb, var(--accent-success, #4caf50) 30%, transparent);
    background: color-mix(in srgb, var(--accent-success, #4caf50) 8%, transparent);
  }

  .rd-q-status--parked {
    color: var(--text-muted);
    border-color: var(--glass-border, rgba(255,255,255,0.06));
    background: color-mix(in srgb, var(--text-muted) 6%, transparent);
  }

  .rd-q-delete {
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: 0.75rem;
    cursor: pointer;
    padding: 2px 6px;
    border-radius: 4px;
    line-height: 1;
    transition: color 0.12s, background 0.12s;
  }

  .rd-q-delete:hover {
    color: #e57373;
    background: rgba(229, 115, 115, 0.1);
  }

  /* ── Evidence items ── */
  .rd-evidence {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .rd-ev-item {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 6px;
    padding: 6px 10px;
    border-radius: 6px;
    border-left: 3px solid var(--glass-border, rgba(255,255,255,0.06));
    transition: border-color 0.15s;
  }

  .rd-ev-item:hover {
    border-left-color: var(--accent-primary, #64b5f6);
  }

  .rd-ev-item--orphan {
    background: color-mix(in srgb, var(--accent-warning, #e6a020) 3%, transparent);
    border-left-color: color-mix(in srgb, var(--accent-warning, #e6a020) 30%, transparent);
  }

  .rd-ev-dot {
    display: inline-block;
    width: 7px;
    height: 7px;
    border-radius: 50%;
    flex-shrink: 0;
    position: relative;
    top: -1px;
  }

  .rd-ev-text {
    background: none;
    border: none;
    padding: 0;
    font: inherit;
    font-size: 0.8rem;
    color: var(--text-secondary);
    line-height: 1.5;
    cursor: pointer;
    text-align: left;
    flex: 1 1 0;
    min-width: 0;
  }

  .rd-ev-text:hover {
    color: var(--text-primary);
  }

  .rd-ev-sources {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    flex-basis: 100%;
    padding-left: 13px;
  }

  .rd-source-chip {
    font-size: 0.58rem;
    color: var(--text-muted);
    background: rgba(255,255,255,0.04);
    padding: 1px 7px;
    border-radius: 10px;
    text-decoration: none;
    border: 1px solid var(--glass-border, rgba(255,255,255,0.06));
    white-space: nowrap;
    transition: color 0.12s, border-color 0.12s;
  }

  .rd-source-chip:hover {
    color: var(--text-primary);
    border-color: var(--accent-primary, #64b5f6);
  }

  .rd-ev-unlink {
    background: none;
    border: none;
    color: var(--text-muted);
    font-size: 0.7rem;
    cursor: pointer;
    padding: 1px 5px;
    border-radius: 4px;
    opacity: 0;
    transition: opacity 0.12s, color 0.12s;
  }

  .rd-ev-item:hover .rd-ev-unlink {
    opacity: 1;
  }

  .rd-ev-unlink:hover {
    color: #e57373;
  }

  .rd-ev-type {
    font-size: 0.58rem;
    color: var(--text-muted);
    text-transform: uppercase;
    letter-spacing: 0.04em;
    opacity: 0.7;
  }

  .rd-ev-empty {
    font-size: 0.75rem;
    color: var(--text-muted);
    margin: 0;
    padding: 4px 0;
    font-style: italic;
  }

  /* ── Link evidence ── */
  .rd-link-wrap {
    position: relative;
    margin-top: 8px;
  }

  .rd-link-btn {
    background: none;
    border: 1px dashed var(--glass-border, rgba(255,255,255,0.06));
    border-radius: 6px;
    padding: 5px 12px;
    color: var(--text-muted);
    font-size: 0.72rem;
    cursor: pointer;
    transition: color 0.12s, border-color 0.12s;
  }

  .rd-link-btn:hover {
    color: var(--accent-primary, #64b5f6);
    border-color: var(--accent-primary, #64b5f6);
  }

  .rd-link-dropdown {
    position: absolute;
    top: 100%;
    left: 0;
    right: 0;
    max-height: 220px;
    overflow-y: auto;
    background: var(--bg-tertiary, #1e1e1e);
    border: 1px solid var(--glass-border, rgba(255,255,255,0.06));
    border-radius: 8px;
    margin-top: 4px;
    z-index: 10;
    padding: 4px;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  .rd-link-option {
    background: none;
    border: none;
    padding: 6px 10px;
    color: var(--text-secondary);
    font-size: 0.75rem;
    cursor: pointer;
    text-align: left;
    border-radius: 6px;
    line-height: 1.4;
    transition: background 0.1s;
  }

  .rd-link-option:hover {
    background: rgba(255,255,255,0.04);
    color: var(--text-primary);
  }

  .rd-link-type {
    font-size: 0.55rem;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    color: var(--accent-primary, #64b5f6);
    margin-right: 6px;
    opacity: 0.7;
  }

  .rd-link-none,
  .rd-link-more {
    font-size: 0.7rem;
    color: var(--text-muted);
    padding: 6px 10px;
    margin: 0;
  }

  /* ── Sections (unlinked, sources) ── */
  .rd-unlinked,
  .rd-sources {
    margin-top: 28px;
    padding-top: 20px;
    border-top: 1px solid var(--glass-border, rgba(255,255,255,0.06));
  }

  .rd-section-header {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 0.75rem;
    font-weight: 700;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    color: var(--text-muted);
    margin: 0 0 10px;
    padding: 0;
  }

  .rd-section-count {
    font-size: 0.6rem;
    font-weight: 600;
    color: var(--accent-warning, #e6a020);
    background: color-mix(in srgb, var(--accent-warning, #e6a020) 12%, transparent);
    border-radius: 10px;
    padding: 1px 7px;
    margin-left: auto;
  }

  /* ── Sources ── */
  .rd-source-list {
    display: flex;
    flex-direction: column;
    gap: 4px;
  }

  .rd-source-pill {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 10px;
    border-radius: 6px;
    text-decoration: none;
    color: var(--text-secondary);
    font-size: 0.78rem;
    transition: background 0.12s;
  }

  .rd-source-pill:hover {
    background: rgba(255,255,255,0.03);
    color: var(--text-primary);
  }

  .rd-pill-num {
    display: inline-flex;
    align-items: center;
    justify-content: center;
    min-width: 18px;
    height: 18px;
    font-size: 0.6rem;
    font-weight: 700;
    color: var(--accent-primary, #64b5f6);
    background: color-mix(in srgb, var(--accent-primary, #64b5f6) 12%, transparent);
    border-radius: 9px;
    padding: 0 4px;
    flex-shrink: 0;
  }

  .rd-pill-label {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
