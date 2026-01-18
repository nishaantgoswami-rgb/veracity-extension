/**
 * Veracity Popup Script
 * Handles popup UI and communication with content/background scripts
 */

// DOM Elements
const pageStatus = document.getElementById('page-status');
const scoreSection = document.getElementById('score-section');
const statsSection = document.getElementById('stats-section');
const scoreNumber = document.getElementById('score-number');
const scoreProgress = document.getElementById('score-progress');
const scoreLabel = document.getElementById('score-label');
const statSource = document.getElementById('stat-source');
const statClaims = document.getElementById('stat-claims');
const statEmotion = document.getElementById('stat-emotion');
const btnFullReport = document.getElementById('btn-full-report');
const btnRefresh = document.getElementById('btn-refresh');
const toggleAuto = document.getElementById('toggle-auto');

// Supported domains list
const SUPPORTED_DOMAINS = [
  'ndtv.com', 'thehindu.com', 'indianexpress.com', 'republicworld.com',
  'zeenews.india.com', 'timesnownews.com', 'thewire.in', 'scroll.in',
  'newslaundry.com', 'opindia.com', 'swarajyamag.com', 'hindustantimes.com',
  'timesofindia.indiatimes.com', 'firstpost.com', 'news18.com', 'theprint.in',
  'thequint.com', 'deccanherald.com', 'livemint.com', 'moneycontrol.com'
];

// Current tab info
let currentTab = null;
let currentAnalysis = null;
let isPolling = false;

/**
 * Initialize popup
 */
async function init() {
  // Get current tab
  const [tab] = await chrome.tabs.query({ active: true, currentWindow: true });
  currentTab = tab;

  // Load settings
  loadSettings();

  // Check if we're on a supported site
  await checkCurrentPage();

  // Set up event listeners
  setupEventListeners();

  // Listen for analysis updates from content script
  chrome.runtime.onMessage.addListener((message) => {
    if (message.type === 'ANALYSIS_COMPLETE' && message.analysis) {
      showAnalysis(message.analysis);
    }
  });
}

/**
 * Load user settings
 */
function loadSettings() {
  chrome.storage.sync.get(['settings'], (data) => {
    const settings = data.settings || { autoAnalyze: true };
    toggleAuto.checked = settings.autoAnalyze;
  });
}

/**
 * Check if hostname matches supported domains
 */
function isSupportedSite(hostname) {
  return SUPPORTED_DOMAINS.some(domain => hostname.includes(domain));
}

/**
 * Check current page status
 */
async function checkCurrentPage() {
  if (!currentTab?.url) {
    showStatus('inactive', 'No page detected', '');
    return;
  }

  let url;
  try {
    url = new URL(currentTab.url);
  } catch {
    showStatus('inactive', 'Invalid URL', '');
    return;
  }

  // Check for chrome:// or other non-web pages
  if (!url.protocol.startsWith('http')) {
    showStatus('inactive', 'Not a web page', url.protocol.replace(':', ''));
    return;
  }

  const hostname = url.hostname;

  // Check if it's a supported news site
  if (!isSupportedSite(hostname)) {
    showStatus('inactive', 'Site not supported', hostname);
    return;
  }

  // Show loading while we check
  showStatus('loading', 'Checking article...', hostname);

  // Try to get analysis from content script (with retry)
  await getAnalysisWithRetry(hostname);
}

/**
 * Try to get analysis from content script, with retries
 */
async function getAnalysisWithRetry(hostname, attempts = 3) {
  for (let i = 0; i < attempts; i++) {
    try {
      const response = await chrome.tabs.sendMessage(currentTab.id, { 
        type: 'GET_ANALYSIS' 
      });
      
      if (response?.analysis) {
        showAnalysis(response.analysis);
        return;
      } else if (response?.isArticle === false) {
        showStatus('inactive', 'Not an article page', hostname);
        return;
      } else if (response?.isAnalyzing) {
        // Analysis in progress, poll for results
        showStatus('loading', 'Analyzing article...', hostname);
        pollForAnalysis(hostname);
        return;
      } else {
        // No analysis yet, might still be loading
        if (i < attempts - 1) {
          await sleep(500);
          continue;
        }
        // Final attempt - show loading and poll
        showStatus('loading', 'Analyzing article...', hostname);
        pollForAnalysis(hostname);
        return;
      }
    } catch (error) {
      // Content script not loaded yet
      if (i < attempts - 1) {
        await sleep(500);
        continue;
      }
      showStatus('inactive', 'Refresh the page', hostname);
    }
  }
}

/**
 * Poll for analysis results
 */
async function pollForAnalysis(hostname) {
  if (isPolling) return;
  isPolling = true;

  const maxAttempts = 20; // 10 seconds max
  for (let i = 0; i < maxAttempts; i++) {
    await sleep(500);
    
    try {
      const response = await chrome.tabs.sendMessage(currentTab.id, { 
        type: 'GET_ANALYSIS' 
      });
      
      if (response?.analysis) {
        showAnalysis(response.analysis);
        isPolling = false;
        return;
      } else if (response?.error) {
        showStatus('error', 'Analysis failed', response.error);
        isPolling = false;
        return;
      }
    } catch {
      // Content script might have been unloaded
      showStatus('error', 'Connection lost', 'Refresh the page');
      isPolling = false;
      return;
    }
  }

  // Timeout
  showStatus('error', 'Analysis timeout', 'Try refreshing');
  isPolling = false;
}

/**
 * Sleep helper
 */
function sleep(ms) {
  return new Promise(resolve => setTimeout(resolve, ms));
}

/**
 * Show status in the status card
 */
function showStatus(type, title, subtitle) {
  pageStatus.className = `status-card status-${type}`;
  pageStatus.querySelector('.status-title').textContent = title;
  pageStatus.querySelector('.status-subtitle').textContent = subtitle;

  // Update icon based on type
  const iconSvg = pageStatus.querySelector('.status-icon svg');
  iconSvg.classList.toggle('spinner', type === 'loading');
  
  switch (type) {
    case 'success':
      iconSvg.innerHTML = '<circle cx="12" cy="12" r="10"/><path d="M9 12l2 2 4-4"/>';
      break;
    case 'warning':
      iconSvg.innerHTML = '<circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/>';
      break;
    case 'error':
      iconSvg.innerHTML = '<circle cx="12" cy="12" r="10"/><line x1="15" y1="9" x2="9" y2="15"/><line x1="9" y1="9" x2="15" y2="15"/>';
      break;
    case 'inactive':
      iconSvg.innerHTML = '<circle cx="12" cy="12" r="10"/><line x1="8" y1="12" x2="16" y2="12"/>';
      break;
    default: // loading
      iconSvg.innerHTML = '<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>';
  }

  // Hide score sections when showing status
  if (type !== 'success' && type !== 'warning') {
    scoreSection.hidden = true;
    statsSection.hidden = true;
    btnFullReport.disabled = true;
  }
}

/**
 * Display analysis results
 */
function showAnalysis(analysis) {
  currentAnalysis = analysis;
  const score = analysis.score;

  // Update status
  let statusType = 'success';
  let statusTitle = 'High Credibility';
  
  if (score < 40) {
    statusType = 'error';
    statusTitle = 'Needs Verification';
  } else if (score < 70) {
    statusType = 'warning';
    statusTitle = 'Mixed Signals';
  }

  const hostname = currentTab?.url ? new URL(currentTab.url).hostname : '';
  showStatus(statusType, statusTitle, hostname);

  // Show score section
  scoreSection.hidden = false;
  statsSection.hidden = false;

  // Animate score with smooth transition
  animateScore(score);
  
  // Set score color class
  scoreSection.className = 'score-section';
  if (score >= 70) {
    scoreSection.classList.add('score-high');
    scoreLabel.textContent = 'High Credibility';
  } else if (score >= 40) {
    scoreSection.classList.add('score-medium');
    scoreLabel.textContent = 'Mixed Signals';
  } else {
    scoreSection.classList.add('score-low');
    scoreLabel.textContent = 'Needs Verification';
  }

  // Update stats
  statSource.textContent = analysis.sourceScore || '--';
  statClaims.textContent = analysis.claimsCount || '0';
  statEmotion.textContent = analysis.emotionalLevel || '--';

  // Enable full report button
  btnFullReport.disabled = false;
}

/**
 * Animate score number and progress
 */
function animateScore(targetScore) {
  const duration = 800;
  const startTime = performance.now();
  const startScore = parseInt(scoreNumber.textContent) || 0;

  function update(currentTime) {
    const elapsed = currentTime - startTime;
    const progress = Math.min(elapsed / duration, 1);
    
    // Ease out cubic
    const eased = 1 - Math.pow(1 - progress, 3);
    
    const currentScore = Math.round(startScore + (targetScore - startScore) * eased);
    scoreNumber.textContent = currentScore;
    scoreProgress.style.strokeDasharray = `${currentScore}, 100`;

    if (progress < 1) {
      requestAnimationFrame(update);
    }
  }

  requestAnimationFrame(update);
}

/**
 * Set up event listeners
 */
function setupEventListeners() {
  // Full report button
  btnFullReport.addEventListener('click', () => {
    if (currentTab?.url) {
      const reportUrl = `https://veracity.life/article?url=${encodeURIComponent(currentTab.url)}`;
      chrome.tabs.create({ url: reportUrl });
    }
  });

  // Refresh button
  btnRefresh.addEventListener('click', async () => {
    btnRefresh.disabled = true;
    btnRefresh.classList.add('spinning');
    
    showStatus('loading', 'Re-analyzing...', '');
    scoreSection.hidden = true;
    statsSection.hidden = true;
    currentAnalysis = null;
    
    try {
      await chrome.tabs.sendMessage(currentTab.id, { type: 'REFRESH_ANALYSIS' });
      
      // Poll for new results
      const hostname = currentTab?.url ? new URL(currentTab.url).hostname : '';
      await pollForAnalysis(hostname);
    } catch (error) {
      showStatus('error', 'Refresh failed', 'Try reloading the page');
    } finally {
      btnRefresh.disabled = false;
      btnRefresh.classList.remove('spinning');
    }
  });

  // Auto-analyze toggle
  toggleAuto.addEventListener('change', () => {
    chrome.storage.sync.get(['settings'], (data) => {
      const settings = data.settings || {};
      settings.autoAnalyze = toggleAuto.checked;
      chrome.storage.sync.set({ settings });
    });
  });
}

// Initialize when DOM is ready
document.addEventListener('DOMContentLoaded', init);
