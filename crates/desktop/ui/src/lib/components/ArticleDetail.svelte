<script lang="ts">
  import type { Article, Claim, DefluffedContent } from '../types';
  import { getProvenanceColor, getConfidenceScore } from '../types';

  interface Props {
    article: Article | null;
    claims: Claim[];
    defluffedContent: DefluffedContent | null;
    isLoading: boolean;
    onClose: () => void;
  }

  let { article, claims, defluffedContent, isLoading, onClose }: Props = $props();

  // Tab state
  let activeTab: 'cleaned' | 'original' | 'claims' = $state('cleaned');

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
</script>

<article class="article-detail">
  {#if !article}
    <div class="empty-state">
      <h3>No article selected</h3>
      <p class="text-secondary">Select an article from the list to view its details</p>
    </div>
  {:else if isLoading}
    <div class="loading-state">
      <span class="spinner"></span>
      <p class="text-secondary">Analyzing article...</p>
    </div>
  {:else}
    <header class="detail-header">
      <button class="back-btn" onclick={onClose} title="Close article">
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
    </section>

    <!-- Fallacies Warning -->
    {#if defluffedContent && defluffedContent.fallacies.length > 0}
      <section class="alert warning">
        <h3>Detected Issues ({defluffedContent.fallacies.length})</h3>
        <ul class="fallacy-list">
          {#each defluffedContent.fallacies as fallacy}
            <li>
              <strong>{fallacy.fallacy_type}:</strong>
              {fallacy.explanation}
            </li>
          {/each}
        </ul>
      </section>
    {/if}

    <!-- Content Tabs -->
    <nav class="tabs">
      <button
        class="tab"
        class:active={activeTab === 'cleaned'}
        onclick={() => (activeTab = 'cleaned')}
      >
        De-fluffed
      </button>
      <button
        class="tab"
        class:active={activeTab === 'original'}
        onclick={() => (activeTab = 'original')}
      >
        Original
      </button>
      <button class="tab" class:active={activeTab === 'claims'} onclick={() => (activeTab = 'claims')}>
        Claims ({claims.length})
      </button>
    </nav>

    <!-- Tab Content -->
    <section class="content">
      {#if activeTab === 'cleaned'}
        <div class="prose">
          {#if defluffedContent}
            {defluffedContent.cleaned}
          {:else}
            {article.text}
          {/if}
        </div>

        {#if defluffedContent && defluffedContent.removed_phrases.length > 0}
          <details class="removed-phrases">
            <summary>
              Removed phrases ({defluffedContent.removed_phrases.length})
            </summary>
            <ul>
              {#each defluffedContent.removed_phrases as phrase}
                <li>
                  <span class="phrase">"{phrase.phrase}"</span>
                  <span class="reason text-muted"> - {phrase.reason}</span>
                </li>
              {/each}
            </ul>
          </details>
        {/if}
      {:else if activeTab === 'original'}
        <div class="prose">
          {article.raw_text || article.text}
        </div>
      {:else if activeTab === 'claims'}
        {#if claims.length === 0}
          <div class="empty-state">
            <p class="text-secondary">No claims extracted yet</p>
          </div>
        {:else}
          <ul class="claims-list">
            {#each claims as claim}
              <li class="claim-card">
                <div class="claim-header">
                  <span
                    class="confidence-badge"
                    class:provenance-high={claim.confidence === 'VeryHigh' ||
                      claim.confidence === 'High'}
                    class:provenance-medium={claim.confidence === 'Medium'}
                    class:provenance-low={claim.confidence === 'Low'}
                  >
                    {getConfidenceLabel(claim.confidence)}
                  </span>
                  {#if claim.is_hearsay}
                    <span class="hearsay-badge">Hearsay</span>
                  {/if}
                </div>
                <p class="claim-text">
                  <strong>{claim.subject}</strong>
                  {claim.predicate}
                  <strong>{claim.object}</strong>
                </p>
                {#if claim.primary_source_url}
                  <a href={claim.primary_source_url} class="source-link" target="_blank">
                    View primary source
                  </a>
                {/if}
              </li>
            {/each}
          </ul>
        {/if}
      {/if}
    </section>

    <!-- Source Link -->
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
    background-color: var(--bg-primary);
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
    border-bottom: 1px solid var(--border-color);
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
    border-bottom: 1px solid var(--border-color);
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
    flex: 1;
    overflow-y: auto;
    padding: var(--spacing-lg);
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
    background-color: rgba(248, 81, 73, 0.2);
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

  .detail-footer {
    padding: var(--spacing-md) var(--spacing-lg);
    border-top: 1px solid var(--border-color);
  }

  .original-link {
    display: inline-flex;
    align-items: center;
    gap: var(--spacing-xs);
    font-size: var(--font-size-sm);
  }
</style>
