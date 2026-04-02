<script lang="ts">
  import type { Article, ExtractedFact, ArticleAnalysisResult, EvidenceChainInfo, CommunityNoteMatchInfo } from '../types';
  import { getProvenanceColor, getSourceRankLabel, getSourceRankColor } from '../types';

  interface Props {
    article: Article | null;
    facts: ExtractedFact[];
    defluffedContent: ArticleAnalysisResult | null;
    evidenceChain: EvidenceChainInfo | null;
    communityNotes: CommunityNoteMatchInfo | null;
    isLoading: boolean;
    analysisProgress: {stage: string; stageLabel: string; percent: number} | null;
    onClose: () => void;
  }

  let { article, facts, defluffedContent, evidenceChain, communityNotes, isLoading, analysisProgress, onClose }: Props = $props();

  let llm = $derived(defluffedContent?.llm_analysis ?? null);

  // Tab state
  let activeTab: 'cleaned' | 'original' | 'claims' | 'provenance' = $state('cleaned');

  function formatDate(dateStr: string | null): string {
    if (!dateStr) return 'Unknown date';
    return new Date(dateStr).toLocaleDateString(undefined, {
      year: 'numeric',
      month: 'long',
      day: 'numeric',
    });
  }

  function getEmotionalScoreLabel(score: number): string {
    if (score < 0.2) return 'Neutral';
    if (score < 0.4) return 'Slightly emotional';
    if (score < 0.6) return 'Moderate bias';
    if (score < 0.8) return 'Highly emotional';
    return 'Extreme bias';
  }

  function getConfidenceLabel(confidence: string): string {
    switch (confidence) {
      case 'VeryHigh':
        return 'Verified';
      case 'High':
        return 'Likely';
      case 'Medium':
        return 'Uncertain';
      case 'Low':
        return 'Unverified';
      default:
        return confidence;
    }
  }

  // Check if content was blocked by bot protection
  const isContentBlocked = $derived(
    article?.text?.startsWith('[Content blocked') ||
    article?.text?.startsWith('[Content unavailable')
  );

  // Determine current analysis stage based on progress/data availability
  type AnalysisStage = 'scraping' | 'provenance' | 'community-notes' | 'defluffing' | 'extracting-facts' | 'saving' | 'complete';

  const currentStage: AnalysisStage = $derived.by(() => {
    if (analysisProgress?.stage) {
      return analysisProgress.stage as AnalysisStage;
    }
    if (communityNotes !== null) return 'complete';
    if (defluffedContent !== null || facts.length > 0) return 'saving';
    if (evidenceChain !== null) return 'community-notes';
    if (article) return 'provenance';
    return 'scraping';
  });

  const stages: { key: AnalysisStage; label: string; description: string }[] = [
    { key: 'scraping', label: 'Loading article', description: 'Fetching and parsing content' },
    { key: 'provenance', label: 'Checking sources', description: 'Tracing primary source credibility' },
    { key: 'community-notes', label: 'Community notes', description: 'Checking for community feedback' },
    { key: 'defluffing', label: 'Analyzing language', description: 'Running de-fluff analysis' },
    { key: 'extracting-facts', label: 'Extracting facts', description: 'Identifying factual statements' },
    { key: 'saving', label: 'Saving article', description: 'Saving the analyzed article' },
    { key: 'complete', label: 'Complete', description: 'Analysis finished' },
  ];

  const currentStageIndex = $derived(stages.findIndex(s => s.key === currentStage));
  const progressPercent = $derived(analysisProgress?.percent ?? Math.max(0, ((currentStageIndex + 1) / stages.length) * 100));
  const progressLabel = $derived(analysisProgress?.stageLabel ?? stages[currentStageIndex]?.label ?? 'Loading...');
  const progressDescription = $derived(stages[currentStageIndex]?.description ?? 'Analyzing...');
</script>

<article class="article-detail">
  {#if !article}
    <div class="empty-state">
      <h3>No article selected</h3>
      <p class="text-secondary">Select an article from the list to view its details</p>
    </div>
  {:else if isLoading}
    <div class="scrollable-content loading-content">
      <header class="detail-header">
        <button class="back-btn" aria-label="Close article" onclick={onClose} title="Close article">
          <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
            <path
              d="M8 0a8 8 0 1 0 0 16A8 8 0 0 0 8 0zm3.5 7.5a.5.5 0 0 1 0 1H5.707l2.147 2.146a.5.5 0 0 1-.708.708l-3-3a.5.5 0 0 1 0-.708l3-3a.5.5 0 1 1 .708.708L5.707 7.5H11.5z"
            />
          </svg>
        </button>
        <div class="header-content">
          <h1>{article.title}</h1>
          <div class="meta">
            {#if article.author}
              <span class="author">{article.author}</span>
              <span class="divider">|</span>
            {/if}
            <span class="date">{formatDate(article.published_at)}</span>
          </div>
        </div>
      </header>

      <div class="loading-state" role="status" aria-live="polite">
      <div class="progress-container">
        <div class="progress-header">
          <span class="progress-stage">{progressLabel}</span>
          <span class="progress-percent">{Math.round(progressPercent)}%</span>
        </div>
        <div class="progress-bar-container" role="progressbar" aria-label="Analysis progress" aria-valuemin="0" aria-valuemax="100" aria-valuenow={Math.round(progressPercent)}>
          <div class="progress-bar" style="width: {progressPercent}%"></div>
        </div>
        <div class="progress-stages">
          {#each stages as stage, idx}
            <div
              class="stage"
              class:active={idx === currentStageIndex}
              class:completed={idx < currentStageIndex}
            >
              <div class="stage-dot">
                {#if idx < currentStageIndex}
                  <svg width="10" height="10" viewBox="0 0 16 16" fill="currentColor">
                    <path d="M13.78 4.22a.75.75 0 0 1 0 1.06l-7.25 7.25a.75.75 0 0 1-1.06 0L2.22 9.28a.75.75 0 1 1 1.06-1.06L6 10.94l6.72-6.72a.75.75 0 0 1 1.06 0z"/>
                  </svg>
                {:else if idx === currentStageIndex}
                  <span class="stage-spinner"></span>
                {/if}
              </div>
              <span class="stage-label">{stage.label}</span>
            </div>
          {/each}
        </div>
        <p class="progress-description">{progressDescription}</p>
      </div>
      </div>
    </div>
  {:else}
  <div class="scrollable-content">
    <header class="detail-header">
      <button class="back-btn" aria-label="Close article" onclick={onClose} title="Close article">
        <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
          <path
            d="M8 0a8 8 0 1 0 0 16A8 8 0 0 0 8 0zm3.5 7.5a.5.5 0 0 1 0 1H5.707l2.147 2.146a.5.5 0 0 1-.708.708l-3-3a.5.5 0 0 1 0-.708l3-3a.5.5 0 1 1 .708.708L5.707 7.5H11.5z"
          />
        </svg>
      </button>
      <div class="header-content">
        <h1>{article.title}</h1>
        <div class="meta">
          {#if article.author}
            <span class="author">{article.author}</span>
            <span class="divider">|</span>
          {/if}
          <span class="date">{formatDate(article.published_at)}</span>
        </div>
      </div>
    </header>

    <!-- Content Blocked Warning -->
    {#if isContentBlocked}
      <section class="content-blocked-alert">
        <div class="blocked-header">
          <svg width="20" height="20" viewBox="0 0 16 16" fill="currentColor">
            <path d="M8.982 1.566a1.13 1.13 0 0 0-1.96 0L.165 13.233c-.457.778.091 1.767.98 1.767h13.713c.889 0 1.438-.99.98-1.767L8.982 1.566zM8 5c.535 0 .954.462.9.995l-.35 3.507a.552.552 0 0 1-1.1 0L7.1 5.995A.905.905 0 0 1 8 5zm.002 6a1 1 0 1 1 0 2 1 1 0 0 1 0-2z"/>
          </svg>
          <span class="blocked-title">Content Protected</span>
        </div>
        <p class="blocked-text">
          This website uses bot protection (like Cloudflare) that prevents automated access. 
          The RSS summary is shown below. Click "View original article" to read the full content in your browser.
        </p>
      </section>
    {/if}

    <!-- Community Notes Alert (shown prominently if found) -->
    {#if communityNotes?.has_notes && communityNotes.best_note}
      <section class="community-note-alert">
        <div class="cn-header">
          <svg width="20" height="20" viewBox="0 0 16 16" fill="currentColor">
            <path d="M8 16A8 8 0 1 0 8 0a8 8 0 0 0 0 16zm.93-9.412-1 4.705c-.07.34.029.533.304.533.194 0 .487-.07.686-.246l-.088.416c-.287.346-.92.598-1.465.598-.703 0-1.002-.422-.808-1.319l.738-3.468c.064-.293.006-.399-.287-.47l-.451-.081.082-.381 2.29-.287zM8 5.5a1 1 0 1 1 0-2 1 1 0 0 1 0 2z"/>
          </svg>
          <span class="cn-title">Community Note</span>
          <span class="cn-helpful">{communityNotes.best_note.helpfulness_display}</span>
        </div>
        <p class="cn-text">{communityNotes.best_note.summary}</p>
        {#if communityNotes.note_count > 1}
          <span class="cn-more">+{communityNotes.note_count - 1} more notes</span>
        {/if}
      </section>
    {/if}

    <!-- Scores Section -->
    <section class="scores">
      <div class="score-card">
        <span class="score-label">Provenance</span>
        <span class="score-value {getProvenanceColor(article.provenance_score)}">
          {article.provenance_score}%
        </span>
      </div>
      <div class="score-card">
        <span class="score-label">Emotional Tone</span>
        <span
          class="score-value"
          class:provenance-low={article.emotional_score > 0.6}
          class:provenance-medium={article.emotional_score > 0.3 && article.emotional_score <= 0.6}
          class:provenance-high={article.emotional_score <= 0.3}
        >
          {getEmotionalScoreLabel(article.emotional_score)}
        </span>
      </div>
      {#if communityNotes?.has_notes}
        <div class="score-card">
          <span class="score-label">Community</span>
          <span class="score-value cn-badge">
            {communityNotes.note_count} Note{communityNotes.note_count !== 1 ? 's' : ''}
          </span>
        </div>
      {/if}
    </section>

    <!-- Fallacies Warning -->
    {#if llm && llm.fallacies.length > 0}
      <section class="alert warning">
        <h3>Detected Issues ({llm.fallacies.length})</h3>
        <ul class="fallacy-list">
          {#each llm.fallacies as fallacy}
            <li>
              <strong>{fallacy.fallacy_type}:</strong>
              {fallacy.explanation}
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <!-- Content Tabs -->
    <div class="tabs" role="tablist" aria-label="Article content">
      <button
        class="tab"
        class:active={activeTab === 'cleaned'}
        onclick={() => (activeTab = 'cleaned')}
        role="tab"
        aria-selected={activeTab === 'cleaned'}
      >
        De-fluffed
      </button>
      <button
        class="tab"
        class:active={activeTab === 'original'}
        onclick={() => (activeTab = 'original')}
        role="tab"
        aria-selected={activeTab === 'original'}
      >
        Original
      </button>
      <button class="tab" class:active={activeTab === 'claims'} onclick={() => (activeTab = 'claims')} role="tab" aria-selected={activeTab === 'claims'}>
        Claims ({facts.length})
      </button>
      <button class="tab" class:active={activeTab === 'provenance'} onclick={() => (activeTab = 'provenance')} role="tab" aria-selected={activeTab === 'provenance'}>
        Sources ({evidenceChain?.nodes.length ?? 0})
      </button>
    </div>

    <!-- Tab Content -->
    <section class="content">
      {#if activeTab === 'cleaned'}
        <div class="prose">
          {#if llm}
            {llm.cleaned}
          {:else}
            {article.text}
          {/if}
        </div>

        {#if llm && llm.removed_phrases.length > 0}
          <details class="removed-phrases">
            <summary>
              Removed phrases ({llm.removed_phrases.length})
            </summary>
            <ul>
              {#each llm.removed_phrases as phrase}
                <li>
                  <span class="phrase">"{phrase.phrase}"</span>
                  <span class="reason text-muted"> - {phrase.reason}</span>
                </li>
              {/each}
            </ul>
          </details>
        {/if}
      {:else if activeTab === 'original'}
        <div class="webview-container">
          <iframe
            src={article.url}
            title="Original article{(() => { try { return ' from ' + new URL(article.url).hostname; } catch { return ''; } })()}"
            referrerpolicy="no-referrer-when-downgrade"
            sandbox="allow-scripts allow-same-origin allow-popups allow-forms"
          ></iframe>
          <div class="webview-fallback">
            <p class="text-secondary">Can't see the article? Some sites block embedded viewing.</p>
            <a href={article.url} target="_blank" rel="noopener" class="open-external-btn">
              Open in browser
              <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor">
                <path d="M8.636 3.5a.5.5 0 0 0-.5-.5H1.5A1.5 1.5 0 0 0 0 4.5v10A1.5 1.5 0 0 0 1.5 16h10a1.5 1.5 0 0 0 1.5-1.5V7.864a.5.5 0 0 0-1 0V14.5a.5.5 0 0 1-.5.5h-10a.5.5 0 0 1-.5-.5v-10a.5.5 0 0 1 .5-.5h6.636a.5.5 0 0 0 .5-.5z"/>
                <path d="M16 .5a.5.5 0 0 0-.5-.5h-5a.5.5 0 0 0 0 1h3.793L6.146 9.146a.5.5 0 1 0 .708.708L15 1.707V5.5a.5.5 0 0 0 1 0v-5z"/>
              </svg>
            </a>
          </div>
        </div>
      {:else if activeTab === 'claims'}
        {#if facts.length === 0}
          <div class="empty-state">
            <p class="text-secondary">No claims extracted yet</p>
          </div>
        {:else}
          <ul class="claims-list">
            {#each facts as fact}
              <li class="claim-card">
                <div class="claim-header">
                  <span
                    class="confidence-badge"
                    class:provenance-high={fact.confidence === 'VeryHigh' ||
                      fact.confidence === 'High'}
                    class:provenance-medium={fact.confidence === 'Medium'}
                    class:provenance-low={fact.confidence === 'Low'}
                  >
                    {getConfidenceLabel(fact.confidence)}
                  </span>
                  {#if fact.is_hearsay}
                    <span class="hearsay-badge">Hearsay</span>
                  {/if}
                </div>
                <p class="claim-text">
                  <strong>{fact.subject}</strong>
                  {fact.predicate}
                  <strong>{fact.object}</strong>
                </p>
                {#if fact.source_sentence}
                  <p class="source-sentence text-muted">"{fact.source_sentence}"</p>
                {/if}
                {#if fact.hearsay_indicators.length > 0}
                  <div class="hearsay-indicators">
                    {#each fact.hearsay_indicators as indicator}
                      <span class="hearsay-indicator">"{indicator.phrase}"</span>
                    {/each}
                  </div>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      {:else if activeTab === 'provenance'}
        {#if !evidenceChain || evidenceChain.nodes.length === 0}
          <div class="empty-state">
            <p class="text-secondary">No sources found in article</p>
          </div>
        {:else}
          <div class="provenance-summary">
            <div class="summary-stats">
              <div class="stat">
                <span class="stat-value {getProvenanceColor(evidenceChain.credibility_score)}">
                  {evidenceChain.credibility_score}%
                </span>
                <span class="stat-label">Credibility</span>
              </div>
              <div class="stat">
                <span class="stat-value">{evidenceChain.summary.total_sources}</span>
                <span class="stat-label">Sources Found</span>
              </div>
              <div class="stat">
                <span class="stat-value provenance-high">{evidenceChain.summary.primary_sources}</span>
                <span class="stat-label">Primary Sources</span>
              </div>
              <div class="stat">
                <span class="stat-value" class:provenance-high={evidenceChain.summary.is_verified}>
                  {evidenceChain.summary.is_verified ? 'Yes' : 'No'}
                </span>
                <span class="stat-label">Verified</span>
              </div>
            </div>
          </div>

          <ul class="evidence-chain">
            {#each evidenceChain.nodes as node, idx}
              <li class="evidence-node" class:primary={node.rank === 'Primary'}>
                <div class="node-connector">
                  <span class="depth-badge">{node.depth}</span>
                  {#if idx < evidenceChain.nodes.length - 1}
                    <div class="connector-line"></div>
                  {/if}
                </div>
                <div class="node-content">
                  <div class="node-header">
                    <span class="rank-badge {getSourceRankColor(node.rank)}">
                      {getSourceRankLabel(node.rank)}
                    </span>
                    <span class="artifact-type">{node.artifact_type}</span>
                    <span class="rank-score">{node.rank_score}%</span>
                  </div>
                  <h4 class="node-title">{node.title || 'Untitled'}</h4>
                  <a href={node.url} class="node-url" target="_blank" rel="noopener">
                    {node.url}
                  </a>
                </div>
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    </section>
  </div>

    <!-- Source Link - Fixed at bottom -->
    <footer class="detail-footer">
      <a href={article.url} target="_blank" class="original-link">
        View original article
        <svg width="12" height="12" viewBox="0 0 16 16" fill="currentColor">
          <path
            d="M8.636 3.5a.5.5 0 0 0-.5-.5H1.5A1.5 1.5 0 0 0 0 4.5v10A1.5 1.5 0 0 0 1.5 16h10a1.5 1.5 0 0 0 1.5-1.5V7.864a.5.5 0 0 0-1 0V14.5a.5.5 0 0 1-.5.5h-10a.5.5 0 0 1-.5-.5v-10a.5.5 0 0 1 .5-.5h6.636a.5.5 0 0 0 .5-.5z"
          />
          <path
            d="M16 .5a.5.5 0 0 0-.5-.5h-5a.5.5 0 0 0 0 1h3.793L6.146 9.146a.5.5 0 1 0 .708.708L15 1.707V5.5a.5.5 0 0 0 1 0v-5z"
          />
        </svg>
      </a>
    </footer>
  {/if}
</article>

<style>
  .article-detail {
    flex: 1;
    height: 100%;
    display: flex;
    flex-direction: column;
    overflow: hidden;
    background: var(--bg-primary);
  }

  .scrollable-content {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
    display: flex;
    flex-direction: column;
  }

  /* When showing webview, don't scroll the outer container */
  .scrollable-content:has(.webview-container) {
    overflow: hidden;
  }

  .empty-state,
  .loading-state {
    flex: 1;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: var(--spacing-md);
  }

  .detail-header {
    display: flex;
    align-items: flex-start;
    gap: var(--spacing-md);
    padding: var(--spacing-lg);
    border-bottom: 1px solid var(--glass-border);
  }

  .back-btn {
    flex-shrink: 0;
    padding: var(--spacing-sm);
    background: transparent;
    color: var(--text-secondary);
  }

  .back-btn:hover {
    color: var(--text-primary);
    background-color: var(--bg-hover);
  }

  .header-content {
    flex: 1;
    min-width: 0;
  }

  .header-content h1 {
    font-size: var(--font-size-xl);
    line-height: 1.3;
    margin-bottom: var(--spacing-sm);
  }

  .meta {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
  }

  .divider {
    color: var(--text-muted);
  }

  .scores {
    display: flex;
    gap: var(--spacing-md);
    padding: var(--spacing-md) var(--spacing-lg);
    border-bottom: 1px solid var(--glass-border-light);
    background: var(--glass-bg-dark);
  }

  .score-card {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-xs);
  }

  .score-label {
    font-size: var(--font-size-xs);
    text-transform: uppercase;
    color: var(--text-muted);
  }

  .score-value {
    font-size: var(--font-size-md);
    font-weight: 600;
  }

  .alert {
    margin: var(--spacing-md) var(--spacing-lg);
  }

  .alert h3 {
    margin-bottom: var(--spacing-sm);
  }

  .fallacy-list {
    list-style: disc;
    padding-left: var(--spacing-lg);
    font-size: var(--font-size-sm);
  }

  .fallacy-list li {
    margin-bottom: var(--spacing-xs);
  }

  .tabs {
    display: flex;
    gap: var(--spacing-xs);
    padding: var(--spacing-sm) var(--spacing-lg);
    border-bottom: 1px solid var(--border-color);
  }

  .tab {
    padding: var(--spacing-sm) var(--spacing-md);
    background: transparent;
    color: var(--text-secondary);
    border-radius: var(--border-radius);
  }

  .tab:hover {
    color: var(--text-primary);
    background-color: var(--bg-hover);
  }

  .tab.active {
    color: var(--text-primary);
    background-color: var(--bg-tertiary);
  }

  .content {
    padding: var(--spacing-lg);
    flex: 1;
    display: flex;
    flex-direction: column;
    min-height: 0;
  }

  /* WebView Container for Original tab */
  .webview-container {
    flex: 1;
    display: flex;
    flex-direction: column;
    margin: calc(-1 * var(--spacing-lg));
    margin-bottom: 0;
    min-height: 400px;
  }

  .webview-container iframe {
    flex: 1;
    width: 100%;
    border: none;
    background: white;
  }

  .webview-fallback {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: var(--spacing-md);
    padding: var(--spacing-sm) var(--spacing-lg);
    background: var(--bg-secondary);
    border-top: 1px solid var(--border-color);
  }

  .webview-fallback p {
    margin: 0;
    font-size: var(--font-size-sm);
  }

  .open-external-btn {
    display: inline-flex;
    align-items: center;
    gap: var(--spacing-xs);
    padding: var(--spacing-xs) var(--spacing-md);
    background: var(--alert-info-bg);
    border: 1px solid color-mix(in srgb, var(--accent-primary) 30%, transparent);
    border-radius: var(--border-radius);
    color: var(--accent-primary);
    font-size: var(--font-size-sm);
    text-decoration: none;
    transition: all 0.15s ease;
  }

  .open-external-btn:hover {
    background: color-mix(in srgb, var(--accent-primary) 20%, transparent);
    border-color: color-mix(in srgb, var(--accent-primary) 50%, transparent);
  }

  .prose {
    font-size: var(--font-size-md);
    line-height: 1.7;
    white-space: pre-wrap;
  }

  .removed-phrases {
    margin-top: var(--spacing-lg);
    padding: var(--spacing-md);
    background-color: var(--bg-secondary);
    border-radius: var(--border-radius);
  }

  .removed-phrases summary {
    cursor: pointer;
    font-weight: 500;
    color: var(--text-secondary);
  }

  .removed-phrases ul {
    margin-top: var(--spacing-md);
    list-style: none;
  }

  .removed-phrases li {
    padding: var(--spacing-xs) 0;
    font-size: var(--font-size-sm);
  }

  .phrase {
    color: var(--accent-danger);
  }

  .claims-list {
    list-style: none;
  }

  .claim-card {
    padding: var(--spacing-md);
    margin-bottom: var(--spacing-md);
    background-color: var(--bg-secondary);
    border-radius: var(--border-radius);
    border-left: 3px solid var(--border-color);
  }

  .claim-header {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    margin-bottom: var(--spacing-sm);
  }

  .confidence-badge,
  .hearsay-badge {
    font-size: var(--font-size-xs);
    padding: 2px 8px;
    border-radius: 4px;
    font-weight: 500;
  }

  .hearsay-badge {
    background-color: var(--alert-danger-bg);
    color: var(--accent-danger);
  }

  .claim-text {
    font-size: var(--font-size-md);
    line-height: 1.5;
  }

  .source-link {
    display: inline-block;
    margin-top: var(--spacing-sm);
    font-size: var(--font-size-sm);
  }

  .source-sentence {
    font-size: var(--font-size-sm);
    font-style: italic;
    margin-top: var(--spacing-sm);
    padding: var(--spacing-xs) var(--spacing-sm);
    background-color: var(--bg-tertiary);
    border-radius: var(--border-radius-sm);
    line-height: 1.4;
  }

  .hearsay-indicators {
    display: flex;
    flex-wrap: wrap;
    gap: var(--spacing-xs);
    margin-top: var(--spacing-sm);
  }

  .hearsay-indicator {
    font-size: var(--font-size-xs);
    color: var(--accent-danger);
    background-color: var(--alert-danger-bg);
    padding: 2px 6px;
    border-radius: 3px;
  }

  .detail-footer {
    flex-shrink: 0;
    height: 52px;
    padding: 0 var(--spacing-lg);
    border-top: 1px solid var(--border-color);
    background: var(--bg-primary);
    display: flex;
    align-items: center;
  }

  .original-link {
    display: inline-flex;
    align-items: center;
    gap: var(--spacing-xs);
    font-size: var(--font-size-sm);
  }

  /* Provenance Tab Styles */
  .provenance-summary {
    margin-bottom: var(--spacing-lg);
    padding: var(--spacing-md);
    background-color: var(--bg-secondary);
    border-radius: var(--border-radius);
  }

  .summary-stats {
    display: flex;
    flex-wrap: wrap;
    gap: var(--spacing-lg);
    justify-content: flex-start;
  }

  .stat {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-xs);
    min-width: 80px;
  }

  .stat-value {
    font-size: var(--font-size-lg);
    font-weight: 600;
  }

  .stat-label {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    text-transform: uppercase;
    white-space: nowrap;
  }

  .evidence-chain {
    list-style: none;
    padding: 0;
  }

  .evidence-node {
    display: flex;
    gap: var(--spacing-md);
    margin-bottom: var(--spacing-md);
  }

  .evidence-node:last-child {
    margin-bottom: 0;
  }

  .evidence-node.primary .node-content {
    border-left-color: var(--accent-success);
  }

  .node-connector {
    display: flex;
    flex-direction: column;
    align-items: center;
    width: 32px;
    flex-shrink: 0;
  }

  .depth-badge {
    width: 28px;
    height: 28px;
    display: flex;
    align-items: center;
    justify-content: center;
    background-color: var(--bg-tertiary);
    border-radius: 50%;
    font-size: var(--font-size-sm);
    font-weight: 600;
    color: var(--text-secondary);
    border: 2px solid var(--border-color);
  }

  .evidence-node.primary .depth-badge {
    border-color: var(--accent-success);
    color: var(--accent-success);
  }

  .connector-line {
    flex: 1;
    width: 2px;
    background-color: var(--border-color);
    margin: var(--spacing-xs) 0;
    min-height: 16px;
  }

  .node-content {
    flex: 1;
    min-width: 0; /* Allow flex item to shrink below content size */
    padding: var(--spacing-md);
    background-color: var(--bg-secondary);
    border-radius: var(--border-radius);
    border-left: 3px solid var(--border-color);
  }

  .node-header {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: var(--spacing-sm);
    margin-bottom: var(--spacing-sm);
  }

  .rank-badge {
    font-size: var(--font-size-xs);
    padding: 2px 8px;
    border-radius: 4px;
    font-weight: 500;
  }

  .rank-primary {
    background-color: color-mix(in srgb, var(--accent-success) 20%, transparent);
    color: var(--accent-success);
  }

  .rank-secondary {
    background-color: color-mix(in srgb, var(--accent-primary) 20%, transparent);
    color: var(--accent-primary);
  }

  .rank-tertiary {
    background-color: color-mix(in srgb, var(--accent-warning) 20%, transparent);
    color: var(--accent-warning);
  }

  .rank-hearsay {
    background-color: color-mix(in srgb, var(--accent-danger) 20%, transparent);
    color: var(--accent-danger);
  }

  .artifact-type {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }

  .rank-score {
    margin-left: auto;
    font-size: var(--font-size-sm);
    font-weight: 500;
    color: var(--text-secondary);
  }

  .node-title {
    font-size: var(--font-size-md);
    font-weight: 500;
    margin-bottom: var(--spacing-xs);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .node-url {
    font-size: var(--font-size-sm);
    color: var(--accent-primary);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    display: block;
  }

  .node-url:hover {
    text-decoration: underline;
  }

  /* Community Notes Styles */
  .community-note-alert {
    margin: var(--spacing-md) var(--spacing-lg);
    padding: var(--spacing-md);
    background-color: var(--alert-info-bg);
    border: 1px solid color-mix(in srgb, var(--accent-primary) 40%, transparent);
    border-radius: var(--border-radius);
    border-left: 4px solid var(--accent-primary);
  }

  .cn-header {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    margin-bottom: var(--spacing-sm);
    color: var(--accent-primary);
  }

  .cn-title {
    font-weight: 600;
    font-size: var(--font-size-sm);
  }

  .cn-helpful {
    margin-left: auto;
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
  }

  .cn-text {
    font-size: var(--font-size-sm);
    line-height: 1.5;
    color: var(--text-primary);
    margin: 0;
  }

  .cn-more {
    display: block;
    margin-top: var(--spacing-sm);
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }

  .cn-badge {
    color: var(--accent-primary);
  }

  /* Content Blocked Warning */
  .content-blocked-alert {
    margin: var(--spacing-md) var(--spacing-lg);
    padding: var(--spacing-md);
    background-color: var(--alert-warning-bg);
    border: 1px solid color-mix(in srgb, var(--accent-warning) 40%, transparent);
    border-radius: var(--border-radius);
    border-left: 4px solid var(--accent-warning);
  }

  .blocked-header {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    margin-bottom: var(--spacing-sm);
    color: var(--accent-warning);
  }

  .blocked-title {
    font-weight: 600;
    font-size: var(--font-size-sm);
  }

  .blocked-text {
    font-size: var(--font-size-sm);
    line-height: 1.5;
    color: var(--text-secondary);
    margin: 0;
  }

  /* Multi-stage Progress UI */
  .progress-container {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--spacing-lg);
    padding: var(--spacing-xl);
    max-width: 400px;
  }

  .progress-header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    width: 100%;
  }

  .progress-stage {
    font-size: var(--font-size-lg);
    font-weight: 600;
    color: var(--text-primary);
  }

  .progress-percent {
    font-size: var(--font-size-md);
    color: var(--text-secondary);
  }

  .progress-bar-container {
    width: 100%;
    height: 6px;
    background-color: var(--bg-tertiary);
    border-radius: 3px;
    overflow: hidden;
  }

  .progress-bar {
    height: 100%;
    background: linear-gradient(90deg, var(--accent-primary), var(--source-independent));
    border-radius: 3px;
    transition: width 0.3s ease;
  }

  .progress-stages {
    display: flex;
    justify-content: space-between;
    width: 100%;
  }

  .stage {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--spacing-xs);
    flex: 1;
  }

  .stage-dot {
    width: 20px;
    height: 20px;
    display: flex;
    align-items: center;
    justify-content: center;
    border-radius: 50%;
    background-color: var(--bg-tertiary);
    color: var(--text-muted);
    transition: all 0.3s ease;
  }

  .stage.completed .stage-dot {
    background-color: var(--accent-success);
    color: var(--text-inverse);
  }

  .stage.active .stage-dot {
    background-color: var(--accent-primary);
    color: var(--text-inverse);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--accent-primary) 30%, transparent);
  }

  .stage-spinner {
    width: 10px;
    height: 10px;
    border: 2px solid var(--glass-border);
    border-top-color: var(--text-primary);
    border-radius: 50%;
    animation: spin 0.8s linear infinite;
  }

  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }

  .stage-label {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    text-align: center;
    transition: color 0.3s ease;
  }

  .stage.active .stage-label,
  .stage.completed .stage-label {
    color: var(--text-primary);
  }

  .progress-description {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    text-align: center;
  }
</style>
