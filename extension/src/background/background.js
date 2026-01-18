/**
 * Veracity Background Service Worker
 * Handles API calls, caching, and badge updates
 */

// Cache for analysis results (URL -> result)
const analysisCache = new Map();
const CACHE_TTL = 1000 * 60 * 60; // 1 hour

/**
 * Get cached analysis or null if expired/missing
 */
function getCachedAnalysis(url) {
  const cached = analysisCache.get(url);
  if (!cached) return null;
  
  if (Date.now() - cached.timestamp > CACHE_TTL) {
    analysisCache.delete(url);
    return null;
  }
  
  return cached.result;
}

/**
 * Cache analysis result
 */
function cacheAnalysis(url, result) {
  analysisCache.set(url, {
    result,
    timestamp: Date.now(),
  });
  
  // Also persist to chrome.storage for cross-session caching
  chrome.storage.local.get(['analysisCache'], (data) => {
    const stored = data.analysisCache || {};
    stored[url] = {
      result,
      timestamp: Date.now(),
    };
    
    // Keep only last 100 entries
    const entries = Object.entries(stored);
    if (entries.length > 100) {
      const sorted = entries.sort((a, b) => b[1].timestamp - a[1].timestamp);
      const trimmed = Object.fromEntries(sorted.slice(0, 100));
      chrome.storage.local.set({ analysisCache: trimmed });
    } else {
      chrome.storage.local.set({ analysisCache: stored });
    }
  });
}

/**
 * Load cached analyses from storage on startup
 */
async function loadCacheFromStorage() {
  return new Promise((resolve) => {
    chrome.storage.local.get(['analysisCache'], (data) => {
      const stored = data.analysisCache || {};
      const now = Date.now();
      
      for (const [url, entry] of Object.entries(stored)) {
        if (now - entry.timestamp < CACHE_TTL) {
          analysisCache.set(url, entry);
        }
      }
      
      console.log(`[Veracity] Loaded ${analysisCache.size} cached analyses`);
      resolve();
    });
  });
}

/**
 * Update extension badge based on score
 */
function updateExtensionBadge(tabId, score) {
  if (score === null) {
    chrome.action.setBadgeText({ tabId, text: '' });
    return;
  }

  let color, text;
  if (score >= 70) {
    color = '#22c55e';
    text = '✓';
  } else if (score >= 40) {
    color = '#eab308';
    text = '!';
  } else {
    color = '#ef4444';
    text = '!!';
  }

  chrome.action.setBadgeBackgroundColor({ tabId, color });
  chrome.action.setBadgeText({ tabId, text });
}

/**
 * Handle messages from content scripts
 */
chrome.runtime.onMessage.addListener((message, sender, sendResponse) => {
  if (message.type === 'ANALYZE_ARTICLE') {
    handleAnalyzeRequest(message.data, sender.tab?.id)
      .then(sendResponse)
      .catch((error) => {
        console.error('[Veracity] Analysis error:', error);
        sendResponse({ error: error.message });
      });
    return true; // Will respond asynchronously
  }

  if (message.type === 'GET_CACHED') {
    const cached = getCachedAnalysis(message.url);
    sendResponse({ cached });
    return false;
  }

  if (message.type === 'UPDATE_BADGE') {
    if (sender.tab?.id) {
      updateExtensionBadge(sender.tab.id, message.score);
    }
    return false;
  }
});

/**
 * Handle analyze request from content script
 */
async function handleAnalyzeRequest(data, tabId) {
  const { url } = data;

  // Check cache first
  const cached = getCachedAnalysis(url);
  if (cached) {
    console.log('[Veracity] Cache hit for:', url);
    if (tabId) updateExtensionBadge(tabId, cached.score);
    return cached;
  }

  // TODO: Call real API when deployed
  // For now, return mock data (actual analysis happens in content script)
  // This is where we'd call the Groq API
  
  console.log('[Veracity] Would analyze:', url);
  return { status: 'use_mock' };
}

/**
 * Handle tab updates - clear badge when navigating away
 */
chrome.tabs.onUpdated.addListener((tabId, changeInfo, tab) => {
  if (changeInfo.status === 'loading') {
    // Clear badge when page starts loading
    chrome.action.setBadgeText({ tabId, text: '' });
  }
});

/**
 * Initialize on install/update
 */
chrome.runtime.onInstalled.addListener((details) => {
  console.log('[Veracity] Extension installed/updated:', details.reason);
  
  // Set default settings
  chrome.storage.sync.get(['settings'], (data) => {
    if (!data.settings) {
      chrome.storage.sync.set({
        settings: {
          enabled: true,
          autoAnalyze: true,
          showBadge: true,
        }
      });
    }
  });
});

// Load cache on startup
loadCacheFromStorage();

console.log('[Veracity] Background service worker initialized');
