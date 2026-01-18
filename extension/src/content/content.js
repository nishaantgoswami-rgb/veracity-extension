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
   * Site-specific article URL patterns based on each site's CMS structure
   */
  const SITE_PATTERNS = {
    // The Hindu - Escenic CMS with .ece extension
    'thehindu.com': {
      article: /\/[a-z0-9-]+(?:\/[a-z0-9-]+)*\/article\d+\.ece/i,
      exclude: /^\/?$|\/topic\/|\/tag\/|\/profile\//i,
    },
    // Indian Express - WordPress with /article/ prefix and numeric ID
    'indianexpress.com': {
      article: /\/article\/[a-z0-9-]+(?:\/[a-z0-9-]+)*\/[a-z0-9-]+\/\d+\/?/i,
      exclude: /^\/?$|\/section\/|\/tag\/|\/author\//i,
    },
    // NDTV - Clean URLs with numeric ID at end
    'ndtv.com': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+-\d{6,}$/i,
      exclude: /^\/?$|\/topic\/|\/search|\/photos\/|\/video\//i,
    },
    // Hindustan Times - 15+ digit timestamp IDs
    'hindustantimes.com': {
      article: /\/[a-z0-9-]+(?:\/[a-z0-9-]+)*\/[a-z0-9-]+-\d{15,}(?:\.html)?$/i,
      exclude: /^\/?$|\/topic\/|\/tag\/|\/author\/|\/photos\//i,
    },
    // Times of India - /articleshow/ with .cms extension
    'timesofindia.indiatimes.com': {
      article: /\/[a-z0-9-]+(?:\/[a-z0-9-]+)*\/articleshow\/\d+\.cms/i,
      exclude: /^\/?$|\/topic\/|\/photostory\/|\/videoshow\//i,
    },
    // Scroll.in - Content type prefix with numeric ID
    'scroll.in': {
      article: /\/(article|latest|video|reel|field|pulse|magazine|roving)\/\d+\/[a-z0-9-]+$/i,
      exclude: /^\/?$|\/topic\/|\/tag\//i,
    },
    // The Wire - Section/slug pattern (more permissive)
    'thewire.in': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+$/i,
      exclude: /^\/?$|\/author\/|\/topic\/|\/all\/|\/tag\//i,
    },
    // Newslaundry - Date-based WordPress or section/slug
    'newslaundry.com': {
      article: /\/(\d{4}\/\d{2}\/\d{2}\/[a-z0-9-]+|[a-z0-9-]+\/[a-z0-9-]+)$/i,
      exclude: /^\/?$|\/tag\/|\/author\/|\/subscriber\//i,
    },
    // Firstpost - Section/slug with .html extension
    'firstpost.com': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+-\d+\.html$/i,
      exclude: /^\/?$|\/tag\/|\/author\//i,
    },
    // News18 - Section/slug with .html extension
    'news18.com': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+-\d+\.html$/i,
      exclude: /^\/?$|\/tag\/|\/author\/|\/photogallery\//i,
    },
    // Zee News - Section/slug pattern
    'zeenews.india.com': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+-\d+(?:\.html)?$/i,
      exclude: /^\/?$|\/tag\/|\/author\/|\/photo-gallery\//i,
    },
    // Times Now News - Similar to Zee
    'timesnownews.com': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+-\d+$/i,
      exclude: /^\/?$|\/topic\/|\/photos\//i,
    },
    // Republic World - Nested sections
    'republicworld.com': {
      article: /\/[a-z0-9-]+(?:-news)?(?:\/[a-z0-9-]+)*\/[a-z0-9-]+$/i,
      exclude: /^\/?$|\/topic\/|\/tag\/|\/live-updates/i,
    },
    // OpIndia - Date-based or section/slug
    'opindia.com': {
      article: /\/(\d{4}\/\d{2}|[a-z0-9-]+)\/[a-z0-9-]+\/?$/i,
      exclude: /^\/?$|\/tag\/|\/author\/|\/category\//i,
    },
    // Swarajya Mag - Section/slug with ID
    'swarajyamag.com': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+$/i,
      exclude: /^\/?$|\/topic\/|\/tag\/|\/author\//i,
    },
    // The Print - Section/slug/ID pattern
    'theprint.in': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+\/\d+\/?$/i,
      exclude: /^\/?$|\/tag\/|\/author\//i,
    },
    // The Quint - Section/slug pattern
    'thequint.com': {
      article: /\/[a-z0-9-]+\/[a-z0-9-]+$/i,
      exclude: /^\/?$|\/topic\/|\/author\/|\/videos\//i,
    },
    // Deccan Herald - Quintype with numeric ID
    'deccanherald.com': {
      article: /\/[a-z0-9-]+(?:\/[a-z0-9-]+)*\/[a-z0-9-]+-\d+(?:\.html)?$/i,
      exclude: /^\/?$|\/tag\/|\/author\/|\/gallery\//i,
    },
    // LiveMint - 14-digit timestamp IDs
    'livemint.com': {
      article: /\/[a-z0-9-]+(?:\/[a-z0-9-]+)*\/[a-z0-9-]+-\d{10,}(?:\.html)?$/i,
      exclude: /^\/?$|\/topic\/|\/search|\/videos\//i,
    },
    // Money Control - Various patterns
    'moneycontrol.com': {
      article: /\/news\/[a-z0-9-]+\/[a-z0-9-]+-\d+\.html/i,
      exclude: /^\/?$|\/tag\/|\/author\/|\/video\//i,
    },
  };

  /**
   * Check if current page is likely a news article
   */
  function isArticlePage() {
    const article = extractArticle();
    
    // Must have reasonable content length
    if (article.wordCount < 100) return false;
    
    // Must have a headline
    if (!article.headline || article.headline.length < 10) return false;
    
    const url = window.location.pathname;
    const hostname = window.location.hostname;
    
    // Find matching site pattern
    const siteKey = Object.keys(SITE_PATTERNS).find(site => hostname.includes(site));
    
    if (siteKey) {
      const patterns = SITE_PATTERNS[siteKey];
      
      // Check exclude patterns first
      if (patterns.exclude && patterns.exclude.test(url)) {
        console.log(`[Veracity] Excluded by site-specific pattern for ${siteKey}`);
        return false;
      }
      
      // Check article pattern
      if (patterns.article.test(url)) {
        console.log(`[Veracity] Matched article pattern for ${siteKey}`);
        return true;
      }
      
      // Fallback for known sites: if 2+ path segments and good content
      const pathSegments = url.split('/').filter(s => s.length > 0);
      if (pathSegments.length >= 2 && article.wordCount >= 300) {
        console.log(`[Veracity] Fallback: ${siteKey} with ${pathSegments.length} segments and ${article.wordCount} words`);
        return true;
      }
      
      console.log(`[Veracity] No match for ${siteKey}: ${url}`);
      return false;
    }
    
    // Generic exclude patterns for unknown sites
    const genericExclude = [
      /^\/?$/,           // Homepage
      /\/search/i,
      /\/tag\//i,
      /\/category\//i,
      /\/author\//i,
      /\/page\/\d+/,
      /\/login/i,
      /\/signup/i,
    ];
    
    if (genericExclude.some(p => p.test(url))) {
      return false;
    }
    
    // Generic article patterns for unknown sites
    const genericArticle = [
      /\/\d{4}\/\d{2}\/[a-z0-9-]+/i,  // Date-based
      /\/article[s]?\/[a-z0-9-]+/i,   // /article/ or /articles/
      /\/[a-z0-9-]+-\d{5,}(?:\.html?)?$/i, // slug-12345.html
      /\.ece$/i,
      /\.cms$/i,
    ];
    
    return genericArticle.some(p => p.test(url));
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
   * Show error state on badge with retry button
   */
  function showBadgeError(badge, message, retryable = true) {
    const inner = badge.querySelector('.veracity-badge-inner');
    const label = badge.querySelector('.veracity-badge-label');
    const icon = badge.querySelector('.veracity-badge-icon');
    const scoreEl = badge.querySelector('.veracity-badge-score');
    const details = badge.querySelector('.veracity-details-content');
    
    // Update main badge
    inner.style.borderColor = '#ef4444';
    label.textContent = message || 'Analysis unavailable';
    label.style.color = '#ef4444';
    icon.innerHTML = `<span style="font-size: 18px;">⚠</span>`;
    icon.style.color = '#ef4444';
    scoreEl.textContent = '';
    
    badge.classList.add('veracity-badge-error');
    
    // Build error details panel
    const errorMessages = {
      'You appear to be offline': {
        detail: 'Check your internet connection and try again.',
        icon: '📡',
      },
      'Analysis timed out': {
        detail: 'The server took too long to respond. This may be due to high traffic.',
        icon: '⏱️',
      },
      'Server temporarily unavailable': {
        detail: 'Our servers are experiencing issues. Please try again in a few minutes.',
        icon: '🔧',
      },
    };
    
    const errorInfo = Object.entries(errorMessages).find(([key]) => 
      message?.includes(key)
    )?.[1] || { detail: 'Something went wrong with the analysis.', icon: '❌' };
    
    details.innerHTML = `
      <div class="veracity-error-panel">
        <div class="veracity-error-icon">${errorInfo.icon}</div>
        <div class="veracity-error-message">${message || 'Analysis failed'}</div>
        <div class="veracity-error-detail">${errorInfo.detail}</div>
        ${retryable ? `
          <button class="veracity-retry-btn" id="veracity-retry-btn">
            <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M23 4v6h-6"/>
              <path d="M1 20v-6h6"/>
              <path d="M3.51 9a9 9 0 0 1 14.85-3.36L23 10M1 14l4.64 4.36A9 9 0 0 0 20.49 15"/>
            </svg>
            Retry Analysis
          </button>
        ` : ''}
      </div>
    `;
    
    // Add retry button handler
    if (retryable) {
      const retryBtn = details.querySelector('#veracity-retry-btn');
      retryBtn?.addEventListener('click', async (e) => {
        e.stopPropagation();
        retryBtn.disabled = true;
        retryBtn.innerHTML = `
          <svg class="veracity-spinner" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="10"/>
          </svg>
          Retrying...
        `;
        
        // Re-analyze
        badge.classList.remove('veracity-badge-error');
        const article = extractArticle();
        
        try {
          isAnalyzing = true;
          analysisError = null;
          label.textContent = 'Analyzing...';
          label.style.color = '';
          icon.innerHTML = `
            <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <circle cx="12" cy="12" r="10"/>
              <path d="M12 6v6l4 2"/>
            </svg>
          `;
          icon.style.color = '';
          inner.style.borderColor = '';
          
          const result = await analyzeArticle(article);
          currentAnalysis = result;
          isAnalyzing = false;
          updateBadge(badge, result);
          
          // Notify background/popup
          chrome.runtime?.sendMessage({
            type: 'ANALYSIS_COMPLETE',
            analysis: result,
          });
        } catch (error) {
          isAnalyzing = false;
          analysisError = error.message || 'Analysis failed';
          showBadgeError(badge, error.message || 'Analysis failed');
        }
      });
    }
    
    badge.querySelector('.veracity-badge-details').hidden = false;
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
   * Fetch with timeout
   */
  async function fetchWithTimeout(url, options, timeout = 30000) {
    const controller = new AbortController();
    const timeoutId = setTimeout(() => controller.abort(), timeout);
    
    try {
      const response = await fetch(url, {
        ...options,
        signal: controller.signal,
      });
      clearTimeout(timeoutId);
      return response;
    } catch (error) {
      clearTimeout(timeoutId);
      if (error.name === 'AbortError') {
        throw new Error('Request timed out');
      }
      throw error;
    }
  }

  /**
   * Check if browser is online
   */
  function isOnline() {
    return navigator.onLine;
  }

  /**
   * Analyze article via API with retry logic
   */
  async function analyzeArticle(article, retries = 2) {
    if (CONFIG.MOCK_MODE) {
      return mockAnalysis(article);
    }

    // Check if offline
    if (!isOnline()) {
      throw new Error('You appear to be offline. Please check your connection.');
    }

    let lastError;
    
    for (let attempt = 0; attempt <= retries; attempt++) {
      try {
        const response = await fetchWithTimeout(CONFIG.API_URL, {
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
        }, 30000); // 30 second timeout

        if (!response.ok) {
          // Don't retry client errors (4xx)
          if (response.status >= 400 && response.status < 500) {
            const errorText = await response.text().catch(() => 'Unknown error');
            throw new Error(`Analysis failed: ${errorText}`);
          }
          // Retry server errors (5xx)
          throw new Error(`Server error: ${response.status}`);
        }

        const data = await response.json();
        
        // Validate response has required fields
        if (typeof data.score !== 'number') {
          throw new Error('Invalid response from server');
        }
        
        return data;
      } catch (error) {
        lastError = error;
        console.warn(`[Veracity] Attempt ${attempt + 1} failed:`, error.message);
        
        // Don't retry if offline or client error
        if (!isOnline() || error.message.includes('Analysis failed:')) {
          break;
        }
        
        // Wait before retry (exponential backoff)
        if (attempt < retries) {
          await new Promise(r => setTimeout(r, 1000 * (attempt + 1)));
        }
      }
    }

    // All retries failed - provide user-friendly error
    console.error('[Veracity] Analysis failed after retries:', lastError);
    
    if (!isOnline()) {
      throw new Error('You appear to be offline');
    } else if (lastError.message.includes('timed out')) {
      throw new Error('Analysis timed out. Try again.');
    } else if (lastError.message.includes('Server error')) {
      throw new Error('Server temporarily unavailable');
    } else {
      throw new Error(lastError.message || 'Analysis failed');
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

  // Handle online/offline events
  window.addEventListener('online', () => {
    console.log('[Veracity] Back online');
    // If we had an offline error, show that we're back online
    if (analysisError?.includes('offline')) {
      const badge = document.getElementById(CONFIG.BADGE_ID);
      if (badge) {
        const details = badge.querySelector('.veracity-details-content');
        if (details) {
          const errorDetail = details.querySelector('.veracity-error-detail');
          if (errorDetail) {
            errorDetail.textContent = 'Connection restored! Click Retry to analyze.';
            errorDetail.style.color = '#4ade80';
          }
        }
      }
    }
  });

  window.addEventListener('offline', () => {
    console.log('[Veracity] Gone offline');
    // If currently analyzing, show offline error
    if (isAnalyzing) {
      isAnalyzing = false;
      analysisError = 'You appear to be offline';
      const badge = document.getElementById(CONFIG.BADGE_ID);
      if (badge) {
        showBadgeError(badge, 'You appear to be offline');
      }
    }
  });

  // Run when DOM is ready
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
