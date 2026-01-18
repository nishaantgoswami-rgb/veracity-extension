/**
 * Veracity Content Script
 * Detects news articles and displays credibility badge
 */

(function() {
  'use strict';

  // Prevent multiple injections
  if (window.__veracityInjected) return;
  window.__veracityInjected = true;

  // Configuration
  const CONFIG = {
    API_URL: 'https://veracity-api.mahakalp.workers.dev/v1/analyze',
    MOCK_MODE: false, // Using real API now
    BADGE_ID: 'veracity-badge',
    MIN_ARTICLE_LENGTH: 500,
  };

  // Score thresholds and colors
  const SCORE_LEVELS = {
    HIGH: { min: 70, color: '#22c55e', label: 'High Credibility', emoji: '✓' },
    MEDIUM: { min: 40, color: '#eab308', label: 'Mixed Signals', emoji: '⚠' },
    LOW: { min: 0, color: '#ef4444', label: 'Needs Verification', emoji: '!' },
  };

  /**
   * Extract article content from the page
   */
  function extractArticle() {
    // Try common article selectors
    const selectors = [
      'article',
      '[role="article"]',
      '.article-body',
      '.story-content',
      '.article-content',
      '.post-content',
      '.entry-content',
      '#article-body',
      '.story-body',
      'main article',
    ];

    let articleElement = null;
    for (const selector of selectors) {
      const el = document.querySelector(selector);
      if (el && el.textContent.length > CONFIG.MIN_ARTICLE_LENGTH) {
        articleElement = el;
        break;
      }
    }

    // Fallback: use main or body
    if (!articleElement) {
      articleElement = document.querySelector('main') || document.body;
    }

    // Extract text content
    const text = articleElement ? articleElement.textContent.trim() : '';
    
    // Extract headline
    const headline = 
      document.querySelector('h1')?.textContent?.trim() ||
      document.querySelector('[class*="headline"]')?.textContent?.trim() ||
      document.title;

    // Extract meta description
    const description = 
      document.querySelector('meta[name="description"]')?.content ||
      document.querySelector('meta[property="og:description"]')?.content ||
      '';

    // Extract publish date
    const publishDate = 
      document.querySelector('time')?.getAttribute('datetime') ||
      document.querySelector('[class*="date"]')?.textContent?.trim() ||
      document.querySelector('meta[property="article:published_time"]')?.content ||
      '';

    // Extract author
    const author =
      document.querySelector('[class*="author"]')?.textContent?.trim() ||
      document.querySelector('meta[name="author"]')?.content ||
      document.querySelector('[rel="author"]')?.textContent?.trim() ||
      '';

    return {
      url: window.location.href,
      hostname: window.location.hostname,
      headline,
      description,
      text: text.slice(0, 10000), // Limit text length
      publishDate,
      author,
      wordCount: text.split(/\s+/).length,
    };
  }

  /**
   * Check if current page is likely a news article
   */
  function isArticlePage() {
    const article = extractArticle();
    
    // Must have reasonable content length
    if (article.wordCount < 100) return false;
    
    // Must have a headline
    if (!article.headline || article.headline.length < 10) return false;
    
    // Check URL patterns that suggest article pages
    const articlePatterns = [
      /\/\d{4}\/\d{2}\//, // Date in URL like /2024/01/
      /\/news\//,
      /\/article\//,
      /\/story\//,
      /\/india\//,
      /\/world\//,
      /\/politics\//,
      /\/business\//,
      /\/tech/,
      /\/opinion\//,
      /-\d+\.html$/,
      /\/[a-z0-9-]+-\d+$/,
    ];

    const url = window.location.pathname;
    const hasArticlePattern = articlePatterns.some(p => p.test(url));
    
    // Exclude common non-article pages
    const excludePatterns = [
      /^\/?$/,           // Homepage
      /\/search/,
      /\/tag\//,
      /\/category\//,
      /\/author\//,
      /\/page\/\d+/,
      /\/videos?\//,
      /\/photos?\//,
      /\/live/,
    ];
    
    const isExcluded = excludePatterns.some(p => p.test(url));
    
    return hasArticlePattern && !isExcluded;
  }

  /**
   * Get score level based on credibility score
   */
  function getScoreLevel(score) {
    if (score >= SCORE_LEVELS.HIGH.min) return SCORE_LEVELS.HIGH;
    if (score >= SCORE_LEVELS.MEDIUM.min) return SCORE_LEVELS.MEDIUM;
    return SCORE_LEVELS.LOW;
  }

  /**
   * Create and inject the credibility badge
   */
  function createBadge() {
    // Remove existing badge if any
    const existing = document.getElementById(CONFIG.BADGE_ID);
    if (existing) existing.remove();

    const badge = document.createElement('div');
    badge.id = CONFIG.BADGE_ID;
    badge.innerHTML = `
      <div class="veracity-badge-inner">
        <div class="veracity-badge-icon">
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="10"/>
            <path d="M12 6v6l4 2"/>
          </svg>
        </div>
        <div class="veracity-badge-content">
          <div class="veracity-badge-label">Analyzing...</div>
          <div class="veracity-badge-score"></div>
        </div>
        <button class="veracity-badge-expand" aria-label="Expand details">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <polyline points="6 9 12 15 18 9"/>
          </svg>
        </button>
        <button class="veracity-badge-close" aria-label="Close badge">
          <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <line x1="18" y1="6" x2="6" y2="18"/>
            <line x1="6" y1="6" x2="18" y2="18"/>
          </svg>
        </button>
      </div>
      <div class="veracity-badge-details" hidden>
        <div class="veracity-details-content"></div>
      </div>
    `;

    // Add event listeners
    badge.querySelector('.veracity-badge-close').addEventListener('click', (e) => {
      e.stopPropagation();
      badge.classList.add('veracity-badge-hidden');
      // Remember dismissal for this session
      sessionStorage.setItem('veracity-dismissed', 'true');
    });

    badge.querySelector('.veracity-badge-expand').addEventListener('click', (e) => {
      e.stopPropagation();
      badge.classList.toggle('veracity-badge-expanded');
    });

    badge.querySelector('.veracity-badge-inner').addEventListener('click', () => {
      badge.classList.toggle('veracity-badge-expanded');
    });

    document.body.appendChild(badge);
    return badge;
  }

  /**
   * Update badge with analysis results
   */
  function updateBadge(badge, result) {
    const level = getScoreLevel(result.score);
    const inner = badge.querySelector('.veracity-badge-inner');
    const icon = badge.querySelector('.veracity-badge-icon');
    const label = badge.querySelector('.veracity-badge-label');
    const scoreEl = badge.querySelector('.veracity-badge-score');
    const details = badge.querySelector('.veracity-details-content');

    // Update styling
    inner.style.borderColor = level.color;
    icon.innerHTML = `<span style="font-size: 18px;">${level.emoji}</span>`;
    icon.style.color = level.color;

    // Update content
    label.textContent = level.label;
    label.style.color = level.color;
    scoreEl.textContent = `${result.score}/100`;

    // Build details panel
    details.innerHTML = `
      <div class="veracity-detail-row">
        <span class="veracity-detail-label">Source Reliability</span>
        <span class="veracity-detail-value">${result.sourceScore || 'N/A'}/100</span>
      </div>
      <div class="veracity-detail-row">
        <span class="veracity-detail-label">Factual Claims</span>
        <span class="veracity-detail-value">${result.claimsCount || 0} found</span>
      </div>
      <div class="veracity-detail-row">
        <span class="veracity-detail-label">Emotional Language</span>
        <span class="veracity-detail-value">${result.emotionalLevel || 'Low'}</span>
      </div>
      ${result.warnings?.length ? `
        <div class="veracity-warnings">
          <div class="veracity-warning-title">Warnings</div>
          ${result.warnings.map(w => `<div class="veracity-warning-item">• ${w}</div>`).join('')}
        </div>
      ` : ''}
      <a href="https://veracity.life/article?url=${encodeURIComponent(window.location.href)}" 
         target="_blank" class="veracity-full-report">
        View Full Report →
      </a>
    `;

    badge.querySelector('.veracity-badge-details').hidden = false;
    badge.classList.add('veracity-badge-ready');
  }

  /**
   * Show error state on badge
   */
  function showBadgeError(badge, message) {
    const label = badge.querySelector('.veracity-badge-label');
    const icon = badge.querySelector('.veracity-badge-icon');
    
    label.textContent = message || 'Analysis unavailable';
    icon.innerHTML = `<span style="font-size: 18px;">⚠</span>`;
    badge.classList.add('veracity-badge-error');
  }

  /**
   * Mock analysis for development
   */
  function mockAnalysis(article) {
    return new Promise((resolve) => {
      // Simulate API delay
      setTimeout(() => {
        // Generate somewhat realistic mock scores based on hostname
        const hostScores = {
          'thewire.in': 78,
          'scroll.in': 75,
          'newslaundry.com': 80,
          'thehindu.com': 72,
          'indianexpress.com': 70,
          'ndtv.com': 65,
          'hindustantimes.com': 62,
          'timesofindia.indiatimes.com': 58,
          'republicworld.com': 35,
          'opindia.com': 30,
          'zeenews.india.com': 45,
        };

        const baseScore = hostScores[article.hostname] || 50;
        const variance = Math.floor(Math.random() * 20) - 10;
        const score = Math.max(10, Math.min(95, baseScore + variance));

        resolve({
          score,
          sourceScore: Math.max(20, Math.min(90, baseScore + Math.floor(Math.random() * 10))),
          claimsCount: Math.floor(Math.random() * 8) + 2,
          emotionalLevel: score > 60 ? 'Low' : score > 40 ? 'Medium' : 'High',
          warnings: score < 50 ? [
            'High emotional language detected',
            'Limited source citations',
          ] : score < 70 ? [
            'Some claims need verification',
          ] : [],
        });
      }, 1500);
    });
  }

  /**
   * Analyze article via API
   */
  async function analyzeArticle(article) {
    if (CONFIG.MOCK_MODE) {
      return mockAnalysis(article);
    }

    try {
      const response = await fetch(CONFIG.API_URL, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
        },
        body: JSON.stringify({
          url: article.url,
          headline: article.headline,
          text: article.text,
          hostname: article.hostname,
        }),
      });

      if (!response.ok) {
        throw new Error(`API error: ${response.status}`);
      }

      return await response.json();
    } catch (error) {
      console.error('[Veracity] Analysis failed:', error);
      throw error;
    }
  }

  // Store current analysis for popup communication
  let currentAnalysis = null;
  let analysisError = null;
  let isArticle = false;
  let isAnalyzing = false;

  /**
   * Main initialization
   */
  async function init() {
    // Check if dismissed this session
    if (sessionStorage.getItem('veracity-dismissed') === 'true') {
      return;
    }

    // Check if this is an article page
    isArticle = isArticlePage();
    if (!isArticle) {
      console.log('[Veracity] Not an article page, skipping');
      return;
    }

    console.log('[Veracity] Article detected, creating badge');

    // Extract article data
    const article = extractArticle();
    console.log('[Veracity] Extracted:', article.headline);

    // Create badge
    const badge = createBadge();

    // Analyze article
    isAnalyzing = true;
    analysisError = null;
    
    try {
      const result = await analyzeArticle(article);
      currentAnalysis = result;
      isAnalyzing = false;
      updateBadge(badge, result);
      
      // Notify background script to update extension badge
      chrome.runtime?.sendMessage({
        type: 'UPDATE_BADGE',
        score: result.score,
      });
      
      // Notify popup that analysis is complete
      chrome.runtime?.sendMessage({
        type: 'ANALYSIS_COMPLETE',
        analysis: result,
      });
      
      console.log('[Veracity] Analysis complete:', result);
    } catch (error) {
      isAnalyzing = false;
      analysisError = error.message || 'Analysis failed';
      showBadgeError(badge, 'Analysis failed');
      console.error('[Veracity] Error:', error);
    }
  }

  /**
   * Handle messages from popup/background
   */
  chrome.runtime?.onMessage?.addListener((message, sender, sendResponse) => {
    switch (message.type) {
      case 'GET_ANALYSIS':
        sendResponse({
          analysis: currentAnalysis,
          isArticle: isArticle,
          isAnalyzing: isAnalyzing,
          error: analysisError,
        });
        break;

      case 'REQUEST_ANALYSIS':
        // Force re-analysis
        (async () => {
          isAnalyzing = true;
          analysisError = null;
          const article = extractArticle();
          try {
            const result = await analyzeArticle(article);
            currentAnalysis = result;
            isAnalyzing = false;
            
            // Update badge if exists
            const badge = document.getElementById(CONFIG.BADGE_ID);
            if (badge) {
              updateBadge(badge, result);
            }
            
            // Notify popup
            chrome.runtime?.sendMessage({
              type: 'ANALYSIS_COMPLETE',
              analysis: result,
            });
            
            sendResponse({ analysis: result });
          } catch (error) {
            isAnalyzing = false;
            analysisError = error.message || 'Analysis failed';
            sendResponse({ error: error.message });
          }
        })();
        return true; // Async response

      case 'REFRESH_ANALYSIS':
        // Clear cache and re-analyze
        currentAnalysis = null;
        analysisError = null;
        sessionStorage.removeItem('veracity-dismissed');
        
        // Remove existing badge
        const existingBadge = document.getElementById(CONFIG.BADGE_ID);
        if (existingBadge) existingBadge.remove();
        
        // Re-initialize
        init();
        sendResponse({ status: 'refreshing' });
        break;

      default:
        sendResponse({ error: 'Unknown message type' });
    }
    return false;
  });

  // Run when DOM is ready
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
