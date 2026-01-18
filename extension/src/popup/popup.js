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

// Current tab info
let currentTab = null;
let currentAnalysis = null;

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
  checkCurrentPage();

  // Set up event listeners
  setupEventListeners();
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
 * Check current page status
 */
async function checkCurrentPage() {
  if (!currentTab?.url) {
    showStatus('inactive', 'No page detected', '');
    return;
  }

  const url = new URL(currentTab.url);
  
  // Check if it's a supported news site
  const supportedDomains = [
    'ndtv.com', 'thehindu.com', 'indianexpress.com', 'republicworld.com',
    'zeenews.india.com', 'timesnownews.com', 'thewire.in', 'scroll.in',
    'newslaundry.com', 'opindia.com', 'swarajyamag.com', 'hindustantimes.com',
    'timesofindia.indiatimes.com', 'firstpost.com', 'news18.com', 'theprint.in',
    'thequint.com', 'deccanherald.com', 'livemint.com', 'moneycontrol.com'
  ];

  const isSupported = supportedDomains.some(domain => 
    url.hostname.includes(domain)
  );

  if (!isSupported) {
    showStatus('inactive', 'Site not supported', url.hostname);
    return;
  }

  // Try to get analysis from content script
  try {
    const response = await chrome.tabs.sendMessage(currentTab.id, { 
      type: 'GET_ANALYSIS' 
    });
    
    if (response?.analysis) {
      showAnalysis(response.analysis);
    } else if (response?.isArticle === false) {
      showStatus('inactive', 'Not an article page', url.hostname);
    } else {
      showStatus('loading', 'Analyzing article...', url.hostname);
      // Request analysis
      requestAnalysis();
    }
  } catch (error) {
    // Content script not loaded yet
    showStatus('inactive', 'Navigate to an article', url.hostname);
  }
}

/**
 * Request analysis from content script
 */
async function requestAnalysis() {
  if (!currentTab?.id) return;

  try {
    const response = await chrome.tabs.sendMessage(currentTab.id, {
      type: 'REQUEST_ANALYSIS'
    });
    
    if (response?.analysis) {
      showAnalysis(response.analysis);
    }
  } catch (error) {
    showStatus('error', 'Analysis failed', 'Try refreshing the page');
  }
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
    default:
      iconSvg.innerHTML = '<circle cx="12" cy="12" r="10"/><path d="M12 6v6l4 2"/>';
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

  showStatus(statusType, statusTitle, currentTab?.url ? new URL(currentTab.url).hostname : '');

  // Show score section
  scoreSection.hidden = false;
  statsSection.hidden = false;

  // Animate score
  scoreNumber.textContent = score;
  scoreProgress.style.strokeDasharray = `${score}, 100`;
  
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
    showStatus('loading', 'Re-analyzing...', '');
    scoreSection.hidden = true;
    statsSection.hidden = true;
    
    try {
      await chrome.tabs.sendMessage(currentTab.id, { type: 'REFRESH_ANALYSIS' });
      // Wait a bit then check for results
      setTimeout(checkCurrentPage, 2000);
    } catch (error) {
      showStatus('error', 'Refresh failed', 'Try reloading the page');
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
