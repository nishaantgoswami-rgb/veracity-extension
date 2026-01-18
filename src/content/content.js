/**
 * Veracity Content Script
 * Detects news articles and displays credibility badge
 * 
 * PRIVACY & SECURITY:
 * - Only runs on whitelisted news domains (see manifest.json)
 * - Does NOT read: forms, inputs, passwords, cookies, localStorage
 * - Does NOT run on: login, account, payment, profile pages
 * - Only sends: URL, headline, article text (public content)
 * - All data sent over HTTPS
 */

(function() {
  'use strict';

  // Prevent multiple injections
  if (window.__veracityInjected) return;
  window.__veracityInjected = true;

  // Configuration
  const CONFIG = {
    API_URL: 'https://veracity-api.mahakalp.workers.dev/v1/analyze',
    MOCK_MODE: false,
    BADGE_ID: 'veracity-badge',
    MIN_ARTICLE_LENGTH: 500,
  };

  // ===========================================
  // SECURITY: Sensitive page detection
  // ===========================================

  /**
   * Check if page contains sensitive elements we should NOT process
   */
  function hasSensitiveContent() {
    // Login/auth forms
    const hasPasswordField = document.querySelector('input[type="password"]') !== null;
    if (hasPasswordField) {
      console.log('[Veracity] Skipping: password field detected');
      return true;
    }

    // Payment/financial forms
    const paymentSelectors = [
      'input[name*="card"]',
      'input[name*="cvv"]',
      'input[name*="credit"]',
      'input[autocomplete="cc-number"]',
      'input[autocomplete="cc-csc"]',
      '[class*="payment"]',
      '[class*="checkout"]',
      '[id*="payment"]',
      '[id*="checkout"]',
    ];
    for (const selector of paymentSelectors) {
      if (document.querySelector(selector)) {
        console.log('[Veracity] Skipping: payment form detected');
        return true;
      }
    }

    // Personal data forms (registration, profile)
    const personalDataSelectors = [
      'input[type="email"][required]',
      'input[autocomplete="email"]',
      'input[name*="phone"]',
      'input[name*="mobile"]',
      'input[name*="address"]',
      'input[autocomplete="tel"]',
      'input[autocomplete="street-address"]',
    ];
    // Only flag if there are multiple personal fields (likely a form, not just newsletter)
    let personalFieldCount = 0;
    for (const selector of personalDataSelectors) {
      if (document.querySelector(selector)) personalFieldCount++;
    }
    if (personalFieldCount >= 2) {
      console.log('[Veracity] Skipping: personal data form detected');
      return true;
    }

    return false;
  }

  /**
   * Check if URL indicates a sensitive page
   */
  function isSensitiveUrl() {
    const url = window.location.href.toLowerCase();
    const pathname = window.location.pathname.toLowerCase();

    const sensitivePatterns = [
      // Authentication
      /\/login/,
      /\/signin/,
      /\/sign-in/,
      /\/signup/,
      /\/sign-up/,
      /\/register/,
      /\/logout/,
      /\/signout/,
      /\/auth/,
      /\/oauth/,
      /\/sso/,
      /\/password/,
      /\/forgot/,
      /\/reset/,
      /\/verify/,
      /\/activate/,
      /\/confirm/,
      
      // Account & Profile
      /\/account/,
      /\/my-account/,
      /\/myaccount/,
      /\/profile/,
      /\/settings/,
      /\/preferences/,
      /\/dashboard/,
      /\/user\//,
      /\/member/,
      
      // Payment & Subscription
      /\/payment/,
      /\/checkout/,
      /\/cart/,
      /\/billing/,
      /\/subscription/,
      /\/subscribe/,
      /\/upgrade/,
      /\/pricing/,
      /\/plans/,
      /\/order/,
      /\/purchase/,
      
      // Admin & Internal
      /\/admin/,
      /\/cms/,
      /\/editor/,
      /\/manage/,
      /\/internal/,
      /\/staff/,
      
      // API & Data endpoints
      /\/api\//,
      /\/graphql/,
      /\/webhook/,
      /\.json$/,
      /\.xml$/,
    ];

    for (const pattern of sensitivePatterns) {
      if (pattern.test(pathname) || pattern.test(url)) {
        console.log('[Veracity] Skipping sensitive URL:', pathname);
        return true;
      }
    }

    return false;
  }

  /**
   * Master security check - returns true if we should NOT process this page
   */
  function shouldSkipPage() {
    // Check URL first (fast)
    if (isSensitiveUrl()) return true;
    
    // Then check page content
    if (hasSensitiveContent()) return true;
    
    return false;
  }

  // Score thresholds and colors
  const SCORE_LEVELS = {
    HIGH: { min: 70, color: '#22c55e', label: 'High Credibility', emoji: '✓' },
    MEDIUM: { min: 40, color: '#eab308', label: 'Mixed Signals', emoji: '⚠' },
    LOW: { min: 0, color: '#ef4444', label: 'Needs Verification', emoji: '!' },
  };

  /**
   * Sanitize text to remove potential PII patterns
   * We're paranoid - better to strip too much than leak data
   */
  function sanitizeText(text) {
    if (!text) return '';
    
    let sanitized = text;
    
    // Remove email addresses
    sanitized = sanitized.replace(/[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}/g, '[EMAIL]');
    
    // Remove phone numbers (various formats)
    sanitized = sanitized.replace(/(\+\d{1,3}[-.\s]?)?\(?\d{3}\)?[-.\s]?\d{3}[-.\s]?\d{4}/g, '[PHONE]');
    sanitized = sanitized.replace(/\+91[-.\s]?\d{10}/g, '[PHONE]');
    
    // Remove what looks like credit card numbers
    sanitized = sanitized.replace(/\d{4}[-\s]?\d{4}[-\s]?\d{4}[-\s]?\d{4}/g, '[CARD]');
    
    // Remove Aadhaar numbers (12 digits)
    sanitized = sanitized.replace(/\d{4}[-\s]?\d{4}[-\s]?\d{4}/g, '[ID]');
    
    // Remove PAN numbers (Indian tax ID)
    sanitized = sanitized.replace(/[A-Z]{5}\d{4}[A-Z]/g, '[PAN]');
    
    return sanitized;
  }

  /**
   * Extract article content from the page
   * SECURITY: Only extracts public article content, not form data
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

    // Clone the element to safely extract text without forms/inputs
    let text = '';
    if (articleElement) {
      const clone = articleElement.cloneNode(true);
      
      // Remove elements we should never read
      const removeSelectors = [
        'form',
        'input',
        'textarea',
        'select',
        'button',
        'script',
        'style',
        'noscript',
        'iframe',
        '[contenteditable="true"]',
        '[class*="comment"]',      // User comments
        '[class*="login"]',
        '[class*="signup"]',
        '[class*="newsletter"]',
        '[class*="subscribe"]',
        '[id*="comment"]',
        '[id*="login"]',
        '[id*="signup"]',
      ];
      
      for (const selector of removeSelectors) {
        clone.querySelectorAll(selector).forEach(el => el.remove());
      }
      
      text = clone.textContent?.trim() || '';
    }
    
    // Sanitize extracted text
    text = sanitizeText(text);
    
    // Extract headline (safe - just text content)
    const headline = 
      document.querySelector('h1')?.textContent?.trim() ||
      document.querySelector('[class*="headline"]')?.textContent?.trim() ||
      document.title;

    // Extract meta description (safe - meta tags are public)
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

    // Extract author (public info)
    const author =
      document.querySelector('[class*="author"]')?.textContent?.trim() ||
      document.querySelector('meta[name="author"]')?.content ||
      document.querySelector('[rel="author"]')?.textContent?.trim() ||
      '';

    return {
      url: window.location.href,
      hostname: window.location.hostname,
      headline: sanitizeText(headline),
      description: sanitizeText(description),
      text: text.slice(0, 10000), // Limit text length
      publishDate,
      author: sanitizeText(author),
      wordCount: text.split(/\s+/).length,
    };
  }

  /**
   * Detect article using content signals (universal approach)
   * Works across all news sites by checking semantic HTML and metadata
   */
  function detectArticleSignals() {
    const signals = {
      score: 0,
      reasons: [],
    };

    // 1. Open Graph type (most reliable - sites explicitly declare content type)
    const ogType = document.querySelector('meta[property="og:type"]')?.content?.toLowerCase();
    if (ogType === 'article' || ogType === 'news' || ogType === 'newsarticle') {
      signals.score += 40;
      signals.reasons.push(`og:type="${ogType}"`);
    }

    // 2. Schema.org Article markup (JSON-LD)
    const jsonLdScripts = document.querySelectorAll('script[type="application/ld+json"]');
    for (const script of jsonLdScripts) {
      try {
        const data = JSON.parse(script.textContent);
        const types = Array.isArray(data) ? data.map(d => d['@type']) : [data['@type']];
        const articleTypes = ['Article', 'NewsArticle', 'ReportageNewsArticle', 'AnalysisNewsArticle', 
                             'OpinionNewsArticle', 'ReviewNewsArticle', 'BlogPosting', 'LiveBlogPosting'];
        if (types.some(t => articleTypes.includes(t))) {
          signals.score += 40;
          signals.reasons.push(`schema.org @type="${types.find(t => articleTypes.includes(t))}"`);
          break;
        }
      } catch (e) { /* ignore parse errors */ }
    }

    // 3. HTML5 <article> element with substantial content
    const articleEl = document.querySelector('article');
    if (articleEl) {
      const articleText = articleEl.textContent?.trim() || '';
      const wordCount = articleText.split(/\s+/).length;
      if (wordCount > 200) {
        signals.score += 25;
        signals.reasons.push(`<article> with ${wordCount} words`);
      } else if (wordCount > 50) {
        signals.score += 10;
        signals.reasons.push(`<article> with ${wordCount} words (short)`);
      }
    }

    // 4. Article publish date meta tags
    const dateSelectors = [
      'meta[property="article:published_time"]',
      'meta[name="publish-date"]',
      'meta[name="pubdate"]',
      'meta[name="date"]',
      'meta[itemprop="datePublished"]',
      'time[datetime]',
    ];
    for (const selector of dateSelectors) {
      if (document.querySelector(selector)) {
        signals.score += 15;
        signals.reasons.push(`publish date (${selector.split('[')[0]})`);
        break;
      }
    }

    // 5. Author information
    const authorSelectors = [
      'meta[name="author"]',
      'meta[property="article:author"]',
      '[rel="author"]',
      '[itemprop="author"]',
      '[class*="author-name"]',
      '[class*="byline"]',
    ];
    for (const selector of authorSelectors) {
      const el = document.querySelector(selector);
      if (el) {
        const authorText = el.content || el.textContent;
        if (authorText && authorText.trim().length > 0) {
          signals.score += 10;
          signals.reasons.push('author info found');
          break;
        }
      }
    }

    // 6. Headline in expected location
    const h1 = document.querySelector('h1');
    const ogTitle = document.querySelector('meta[property="og:title"]')?.content;
    if (h1 && ogTitle && h1.textContent.trim().length > 20) {
      signals.score += 10;
      signals.reasons.push('h1 headline present');
    }

    // 7. News-specific meta tags
    const newsMetaSelectors = [
      'meta[property="article:section"]',
      'meta[property="article:tag"]',
      'meta[name="news_keywords"]',
      'meta[name="keywords"]',
    ];
    for (const selector of newsMetaSelectors) {
      if (document.querySelector(selector)) {
        signals.score += 5;
        signals.reasons.push('news meta tags');
        break;
      }
    }

    return signals;
  }

  /**
   * Check if URL suggests non-article page
   */
  function isExcludedUrl(pathname) {
    const excludePatterns = [
      /^\/?$/,                    // Homepage
      /^\/+$/,                    // Just slashes
      /\/search/i,                // Search pages
      /\/tag\//i,                 // Tag archives
      /\/tags\//i,
      /\/topic\//i,               // Topic pages
      /\/topics\//i,
      /\/category\//i,            // Category archives
      /\/categories\//i,
      /\/author\//i,              // Author pages
      /\/authors\//i,
      /\/profile\//i,             // Profile pages
      /\/page\/\d+/i,             // Pagination
      /\/photo-?gallery/i,        // Photo galleries
      /\/photos?\/?$/i,
      /\/video\/?$/i,             // Video sections
      /\/videos?\/?$/i,
      /\/live-?blog/i,            // Live blogs (different from articles)
      /\/live\/?$/i,              // Live pages
      /\/login/i,                 // Auth pages
      /\/signup/i,
      /\/register/i,
      /\/subscribe/i,
      /\/subscription/i,
      /\/newsletter/i,
      /\/contact/i,               // Static pages
      /\/about/i,
      /\/privacy/i,
      /\/terms/i,
      /\/advertise/i,
      /\/rss/i,                   // Feed pages
      /\/feed/i,
      /\/sitemap/i,
    ];

    return excludePatterns.some(p => p.test(pathname));
  }

  /**
   * Check if current page is likely a news article
   * Uses content-based detection (universal) with URL as secondary signal
   */
  function isArticlePage() {
    const pathname = window.location.pathname;

    // Quick exclude for obvious non-article URLs
    if (isExcludedUrl(pathname)) {
      console.log('[Veracity] Excluded by URL pattern:', pathname);
      return false;
    }

    // Get content-based signals
    const signals = detectArticleSignals();
    console.log('[Veracity] Article signals:', signals.score, signals.reasons);

    // High confidence: strong content signals
    if (signals.score >= 50) {
      console.log('[Veracity] High confidence article detected');
      return true;
    }

    // Medium confidence: some signals + reasonable content
    if (signals.score >= 25) {
      const article = extractArticle();
      if (article.wordCount >= 200 && article.headline?.length >= 20) {
        console.log('[Veracity] Medium confidence article with good content');
        return true;
      }
    }

    // Low confidence: check if URL looks like an article
    if (signals.score >= 10) {
      const articleUrlPatterns = [
        /\/\d{4}\/\d{2}\/\d{2}\//,     // Date path /2024/01/15/
        /\/\d{4}\/\d{2}\//,             // Month path /2024/01/
        /article\d+/i,                  // article12345
        /\/articleshow\//i,             // TOI pattern
        /-\d{6,}(?:\.html?)?$/i,        // slug-123456.html
        /\.ece$/i,                      // Escenic CMS
        /\.cms$/i,                      // Times CMS
        /\/news\/[^/]+\/[^/]+/i,        // /news/section/article
        /\/[^/]+-[^/]+-[^/]+$/i,        // multi-word-slug pattern
      ];

      if (articleUrlPatterns.some(p => p.test(pathname))) {
        const article = extractArticle();
        if (article.wordCount >= 150) {
          console.log('[Veracity] Low confidence but URL pattern match with content');
          return true;
        }
      }
    }

    console.log('[Veracity] Not detected as article. Score:', signals.score);
    return false;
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
    // SECURITY: Skip sensitive pages entirely
    if (shouldSkipPage()) {
      console.log('[Veracity] Skipping page for security reasons');
      return;
    }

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
