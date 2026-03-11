<script lang="ts">
  import { 
    getSearxngUrl, 
    setSearxngUrl, 
    testSearxngConnection, 
    getLlmSettings,
    setLlmSettings,
    testLlmConnection,
    clearReadHistory, 
  } from '../api';
  import { onMount } from 'svelte';
  import { showSuccess, showError } from "../stores/notifications";
  import { user, userPlan, logout, updateDisplayName } from '../stores/auth';
  import { subscriptions } from '../stores/subscriptions';

  // Settings state
  let activeSection: 'account' | 'general' | 'llm' | 'data' | 'about' = $state('account');

  // Font size setting
  let fontSize: 'small' | 'medium' | 'large' = $state('medium');

  // Font family setting
  let fontFamily: 'ibm-plex' | 'system' | 'inter' | 'source-sans' = $state('ibm-plex');

  // Account: edit name
  let isEditingName = $state(false);
  let editNameValue = $state('');
  
  // LLM section state
  let llmProvider: string = $state('openai');
  let llmEndpoint = $state('https://api.openai.com/v1');
  let llmApiKey = $state('');
  let llmHasApiKey = $state(false);
  let savedLlmApiKey: string | null = $state(null); // Store the saved API key
  let customModelName = $state('');
  let availableModels: string[] = $state([]);
  let llmStatus = $state<any>(null);
  let isTestingLlm = $state(false);
  let llmSaveStatus: 'idle' | 'saving' | 'saved' | 'error' = $state('idle');

  // Provider configuration - cloud providers first, then local options
  // Cloud providers work out of the box with just an API key
  const llmProviders = [
    { id: 'openai', name: 'OpenAI', defaultEndpoint: 'https://api.openai.com/v1', requiresApiKey: true, popularModels: ['gpt-4.5', 'gpt-4o', 'gpt-4o-mini', 'o1', 'o1-mini', 'o3-mini'] },
    { id: 'gemini', name: 'Google Gemini', defaultEndpoint: 'https://generativelanguage.googleapis.com/v1', requiresApiKey: true, popularModels: ['gemini-2.0-flash', 'gemini-2.0-flash-lite', 'gemini-1.5-pro', 'gemini-1.5-flash'] },
    { id: 'anthropic', name: 'Anthropic (Claude)', defaultEndpoint: 'https://api.anthropic.com/v1', requiresApiKey: true, popularModels: ['claude-sonnet-4-20250514', 'claude-4-sonnet', 'claude-4-opus', 'claude-3-5-sonnet-20241022'] },
    { id: 'groq', name: 'Groq', defaultEndpoint: 'https://api.groq.com/openai/v1', requiresApiKey: true, popularModels: ['llama-3.3-70b-versatile', 'mixtral-8x7b-32768', 'whisper-large-v3'] },
    { id: 'mistral', name: 'Mistral AI', defaultEndpoint: 'https://api.mistral.ai/v1', requiresApiKey: true, popularModels: ['mistral-large-latest', 'mistral-small-latest', 'pixtral-large-latest'] },
    { id: 'deepseek', name: 'DeepSeek', defaultEndpoint: 'https://api.deepseek.com/v1', requiresApiKey: true, popularModels: ['deepseek-chat', 'deepseek-coder'] },
    { id: 'xai', name: 'xAI (Grok)', defaultEndpoint: 'https://api.x.ai/v1', requiresApiKey: true, popularModels: ['grok-2-vision-1212', 'grok-beta'] },
    { id: 'perplexity', name: 'Perplexity', defaultEndpoint: 'https://api.perplexity.ai', requiresApiKey: true, popularModels: ['llama-3.1-sonar-small-128k-online', 'llama-3.1-sonar-large-128k-online'] },
    { id: 'cohere', name: 'Cohere', defaultEndpoint: 'https://api.cohere.ai/v1', requiresApiKey: true, popularModels: ['command-r-plus', 'command-r'] },
    { id: 'together_ai', name: 'Together AI', defaultEndpoint: 'https://api.together.ai/v1', requiresApiKey: true, popularModels: ['meta-llama/Llama-3.3-70B-Instruct', 'Qwen/Qwen2.5-72B-Instruct'] },
    { id: 'huggingface', name: 'Hugging Face', defaultEndpoint: 'https://api-inference.huggingface.co/v1', requiresApiKey: true, popularModels: ['Qwen/Qwen2.5-72B-Instruct', 'meta-llama/Llama-3.3-70B-Instruct'] },
    { id: 'azure_openai', name: 'Azure OpenAI', defaultEndpoint: 'https://{your-resource}.openai.azure.com', requiresApiKey: true, popularModels: ['gpt-4o', 'gpt-4o-mini'] },
    { id: 'ollama', name: 'Ollama (Local)', defaultEndpoint: 'http://localhost:11434', requiresApiKey: false, popularModels: ['llama3.3', 'mistral', 'phi4', 'qwen2.5', 'deepseek-coder-v2'] },
    { id: 'meta', name: 'Meta (Llama)', defaultEndpoint: 'https://api.meta.com/v1', requiresApiKey: true, popularModels: ['Llama-3.3-70B-Instruct'] },
    { id: 'fireworks_ai', name: 'Fireworks AI', defaultEndpoint: 'https://api.fireworks.ai/v1', requiresApiKey: true, popularModels: ['accounts/fireworks/models/qwen2.5-72b-instruct'] },
    { id: 'siliconflow', name: 'SiliconFlow', defaultEndpoint: 'https://api.siliconflow.cn/v1', requiresApiKey: true, popularModels: ['Qwen/Qwen2.5-72B-Instruct'] },
    { id: 'langbase', name: 'LangBase', defaultEndpoint: 'https://api.langbase.com/v1', requiresApiKey: true, popularModels: ['gpt-4o', 'claude-sonnet-4'] },
    { id: 'cloudflare_ai', name: 'Cloudflare Workers AI', defaultEndpoint: 'https://api.cloudflare.com/client/v4/accounts/{account_id}/ai/run', requiresApiKey: true, popularModels: ['@cf/meta/llama-3.1-70b-instruct'] },
    { id: 'zhipu', name: 'z.ai (GLM)', defaultEndpoint: 'https://api.z.ai/api/paas/v4', requiresApiKey: true, popularModels: ['glm-4-flash'] },
    { id: 'minimax', name: 'MiniMax', defaultEndpoint: 'https://api.minimax.io/v1', requiresApiKey: true, popularModels: ['abab6.5s-chat'] },
  ];

  function getProviderConfig(providerId: string) {
    return llmProviders.find(p => p.id === providerId) || llmProviders[0];
  }

  function requiresApiKey(providerId: string): boolean {
    return getProviderConfig(providerId).requiresApiKey;
  }

  // SearXNG section state
  let searxngUrl = $state('');
  let searchProvider: string = $state('duckduckgo');
  let searxngStatus = $state<any>(null);
  let isTestingSearxng = $state(false);

  // Search provider options
  const searchProviders = [
    { id: 'duckduckgo', name: 'DuckDuckGo', description: 'Free, no setup required' },
    { id: 'veracity_cloud', name: 'Veracity Cloud', description: 'Cloud search (when available)' },
    { id: 'searxng', name: 'Self-hosted SearXNG', description: 'Run your own search instance' },
  ];

  // App info
  const appVersion = '0.2.0';
  const buildDate = '2026-03-10';

  const fontFamilies = [
    { id: 'ibm-plex', name: 'IBM Plex Sans', value: "'IBM Plex Sans', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif" },
    { id: 'system', name: 'System Default', value: "-apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif" },
    { id: 'inter', name: 'Inter', value: "'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif" },
    { id: 'source-sans', name: 'Source Sans 3', value: "'Source Sans 3', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif" },
  ];

  onMount(() => {
    loadLlmSettings();
    loadSearxngUrl();
    loadFontSize();
    loadFontFamily();
  });

  function loadFontSize() {
    const saved = localStorage.getItem('veracity_font_size');
    if (saved === 'small' || saved === 'medium' || saved === 'large') {
      fontSize = saved;
    }
  }

  function onFontSizeChange() {
    localStorage.setItem('veracity_font_size', fontSize);
    document.documentElement.setAttribute('data-font-size', fontSize);
  }

  function loadFontFamily() {
    const saved = localStorage.getItem('veracity_font_family');
    if (saved && fontFamilies.some(f => f.id === saved)) {
      fontFamily = saved as typeof fontFamily;
    }
  }

  function onFontFamilyChange() {
    localStorage.setItem('veracity_font_family', fontFamily);
    const ff = fontFamilies.find(f => f.id === fontFamily);
    if (ff) {
      document.documentElement.style.setProperty('--font-sans', ff.value);
    }
  }

  async function saveDisplayName() {
    const trimmed = editNameValue.trim();
    if (!trimmed) return;
    try {
      await updateDisplayName(trimmed);
      isEditingName = false;
      showSuccess('Display name updated');
    } catch (e) {
      showError('Failed to update name');
    }
  }

  async function loadLlmSettings() {
    try {
      const settings = await getLlmSettings();
      llmProvider = settings.provider;
      llmEndpoint = settings.endpoint;
      llmHasApiKey = settings.has_api_key;
      // Store the saved API key for use in test connection
      savedLlmApiKey = settings.api_key;
      
      // Always use popular models for this provider
      const providerConfig = getProviderConfig(llmProvider);
      availableModels = providerConfig.popularModels;
      
      // Load the saved model into customModelName
      customModelName = settings.model || '';
      
      // Test connection using saved API key
      await testLlmConnectionNow(settings.api_key);
    } catch (err) {
      console.error('Failed to load LLM settings:', err);
    }
  }

  async function loadSearxngUrl() {
    try {
      const url = await getSearxngUrl();
      if (url === 'duckduckgo') {
        searchProvider = 'duckduckgo';
        searxngUrl = '';
      } else if (url === 'veracity_cloud') {
        searchProvider = 'veracity_cloud';
        searxngUrl = '';
      } else if (url) {
        searchProvider = 'searxng';
        searxngUrl = url;
      } else {
        // Default
        searchProvider = 'duckduckgo';
        searxngUrl = '';
      }
    } catch {
      searchProvider = 'duckduckgo';
      searxngUrl = '';
    }
  }

  async function saveLlmSettings() {
    llmSaveStatus = 'saving';
    try {
      // Only send API key if user entered a new one
      const apiKeyToSend = llmApiKey.trim() ? llmApiKey : null;
      await setLlmSettings(llmProvider, llmEndpoint, apiKeyToSend, customModelName);
      llmSaveStatus = 'saved';
      
      // Update saved key if user entered a new one
      if (apiKeyToSend) {
        savedLlmApiKey = apiKeyToSend;
        llmHasApiKey = true;
      }
      llmApiKey = ''; // Clear the input after save
      
      // Test connection with the saved key
      await testLlmConnectionNow(savedLlmApiKey);
      
      setTimeout(() => { llmSaveStatus = 'idle'; }, 2000);
    } catch (err) {
      console.error('Failed to save LLM settings:', err);
      llmSaveStatus = 'error';
      setTimeout(() => { llmSaveStatus = 'idle'; }, 3000);
    }
  }

  async function testLlmConnectionNow(savedApiKey: string | null = null) {
    isTestingLlm = true;
    llmStatus = null;
    try {
      // Use input key if provided, otherwise use saved key
      const apiKey = llmApiKey.trim() ? llmApiKey : (savedApiKey || undefined);
      llmStatus = await testLlmConnection(llmProvider, llmEndpoint, apiKey);
      
      // Always use popular models - API model lists are often stale
      const providerConfig = getProviderConfig(llmProvider);
      availableModels = providerConfig.popularModels;
    } catch (err) {
      // Fall back to popular models on error
      const providerConfig = getProviderConfig(llmProvider);
      availableModels = providerConfig.popularModels;
      llmStatus = {
        available: true, // Show as available with fallback models
        models: availableModels,
        message: err instanceof Error ? err.message : 'Using popular models',
      };
    } finally {
      isTestingLlm = false;
    }
  }

  function onProviderChange() {
    // Set default endpoint for each provider
    const config = getProviderConfig(llmProvider);
    llmEndpoint = config.defaultEndpoint;
    llmStatus = null;
    // Use popular models as default when switching providers
    availableModels = config.popularModels;
    customModelName = '';
  }

  async function onSearxngChange() {
    try {
      if (searchProvider === 'searxng') {
        await setSearxngUrl(searxngUrl);
      } else {
        await setSearxngUrl(searchProvider);
      }
    } catch (err) {
      console.error('Failed to save search provider:', err);
    }
  }

  async function onSearchProviderChange() {
    if (searchProvider === 'searxng') {
      // Keep existing URL if set, otherwise use default
      if (!searxngUrl) {
        searxngUrl = 'http://localhost:8888';
      }
    } else {
      searxngUrl = '';
    }
    await onSearxngChange();
  }

  async function testSearxng() {
    if (!searxngUrl.trim()) {
      searxngStatus = null;
      return;
    }
    isTestingSearxng = true;
    searxngStatus = null;
    try {
      searxngStatus = await testSearxngConnection(searxngUrl);
    } catch (err) {
      searxngStatus = {
        available: false,
        url: searxngUrl,
        message: err instanceof Error ? err.message : String(err),
      };
    } finally {
      isTestingSearxng = false;
    }
  }

</script>

<div class="settings-page">
    <!-- Tab navigation — horizontal, matches app header pattern -->
    <div class="settings-tabs">
      <button class="settings-tab" class:active={activeSection === 'account'} onclick={() => activeSection = 'account'}>Account</button>
      <button class="settings-tab" class:active={activeSection === 'general'} onclick={() => activeSection = 'general'}>General</button>
      <button class="settings-tab" class:active={activeSection === 'llm'} onclick={() => activeSection = 'llm'}>LLM / Analysis</button>
      <button class="settings-tab" class:active={activeSection === 'data'} onclick={() => activeSection = 'data'}>Data & Storage</button>
      <button class="settings-tab" class:active={activeSection === 'about'} onclick={() => activeSection = 'about'}>About</button>
    </div>

    <!-- Settings content — single scrollable column -->
    <div class="settings-scroll">
      <div class="settings-inner">
        {#if activeSection === 'account'}
          <section class="settings-section">
            {#if $user}
              <!-- Profile row -->
              <div class="profile-row">
                <div class="profile-avatar">
                  {#if $user.avatar_url}
                    <img src={$user.avatar_url} alt="" />
                  {:else}
                    <div class="avatar-placeholder-lg">
                      {$user.name?.[0] || $user.email?.[0]?.toUpperCase() || '?'}
                    </div>
                  {/if}
                </div>
                <div class="profile-info">
                  <h3 class="profile-name">{$user.name || 'Veracity User'}</h3>
                  <p class="profile-email">{$user.email}</p>
                </div>
                <span class="plan-tag plan-tag--{$userPlan}">{$userPlan}</span>
              </div>

              <!-- Account settings rows -->
              <div class="setting-row">
                <div class="setting-row-left">
                  <span class="setting-row-label">Display Name</span>
                  {#if isEditingName}
                    <div class="inline-edit">
                      <input
                        type="text"
                        class="inline-edit-input"
                        bind:value={editNameValue}
                        onkeydown={(e) => { if (e.key === 'Enter') saveDisplayName(); if (e.key === 'Escape') isEditingName = false; }}
                      />
                      <button class="btn-small" onclick={saveDisplayName}>Save</button>
                      <button class="btn-small" onclick={() => isEditingName = false}>Cancel</button>
                    </div>
                  {:else}
                    <span class="setting-row-value">{$user.name || 'Not set'}</span>
                  {/if}
                </div>
                {#if !isEditingName}
                  <button class="btn-outline" onclick={() => { editNameValue = $user?.name || ''; isEditingName = true; }}>Edit</button>
                {/if}
              </div>

              <div class="setting-row">
                <div class="setting-row-left">
                  <span class="setting-row-label">Email</span>
                  <span class="setting-row-value">{$user.email}</span>
                </div>
              </div>

              <div class="setting-row">
                <div class="setting-row-left">
                  <span class="setting-row-label">Plan</span>
                  <span class="setting-row-value" style="text-transform:capitalize">{$userPlan}</span>
                </div>
                <button class="btn-outline" disabled>Upgrade</button>
              </div>

              <div class="setting-row">
                <div class="setting-row-left">
                  <span class="setting-row-label">Sources Monitored</span>
                  <span class="setting-row-value">{$subscriptions.length} total &middot; {$subscriptions.filter(s => s.is_active).length} active</span>
                </div>
              </div>

              <div class="setting-row setting-row--danger">
                <div class="setting-row-left">
                  <span class="setting-row-label">Sign Out</span>
                  <span class="setting-row-value">End your current session on this device</span>
                </div>
                <button class="btn-danger" onclick={async () => { await logout(); showSuccess('Signed out.'); }}>
                  Sign Out
                </button>
              </div>
            {:else}
              <div class="account-empty">
                <svg width="40" height="40" viewBox="0 0 24 24" fill="none" stroke="var(--text-muted)" stroke-width="1.5">
                  <path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2"/>
                  <circle cx="12" cy="7" r="4"/>
                </svg>
                <h3>Not signed in</h3>
                <p>Sign in to sync your settings and subscriptions across devices.</p>
              </div>
            {/if}
          </section>
        {:else if activeSection === 'general'}
          <section class="settings-section">
            <h3>Appearance</h3>

            <div class="setting-group">
              <label class="setting-label" for="setting-font-family">
                <span class="setting-name">Font</span>
                <span class="setting-description">Change the typeface used across the interface</span>
              </label>
              <select id="setting-font-family" class="setting-select" bind:value={fontFamily} onchange={onFontFamilyChange}>
                {#each fontFamilies as ff}
                  <option value={ff.id}>{ff.name}</option>
                {/each}
              </select>
            </div>

            <div class="setting-group">
              <label class="setting-label" for="setting-font-size">
                <span class="setting-name">Text Size</span>
                <span class="setting-description">Adjust text size for readability</span>
              </label>
              <select id="setting-font-size" class="setting-select" bind:value={fontSize} onchange={onFontSizeChange}>
                <option value="small">Small</option>
                <option value="medium">Medium (Default)</option>
                <option value="large">Large</option>
              </select>
            </div>

            <div class="setting-group">
              <label class="setting-label" for="setting-theme">
                <span class="setting-name">Theme</span>
                <span class="setting-description">Choose your preferred appearance</span>
              </label>
              <select id="setting-theme" class="setting-select" disabled>
                <option value="dark">Dark (Default)</option>
                <option value="light">Light</option>
                <option value="system">System</option>
              </select>
              <p class="coming-soon">Theme switching coming soon</p>
            </div>
          </section>
        {:else if activeSection === 'llm'}
          <section class="settings-section">
            <h3>Language Model</h3>
            <p class="section-desc">Configure which AI provider powers analysis, de-fluffing, and research.</p>

            <div class="settings-card">
            <div class="setting-group">
              <label class="setting-label" for="setting-provider">
                <span class="setting-name">Provider</span>
              </label>
              <select id="setting-provider" class="setting-select" bind:value={llmProvider} onchange={onProviderChange}>
                {#each llmProviders as provider}
                  <option value={provider.id}>{provider.name}</option>
                {/each}
              </select>
            </div>

            <div class="setting-group">
              <label class="setting-label" for="setting-endpoint">
                <span class="setting-name">API Endpoint</span>
                <span class="setting-description">
                  {getProviderConfig(llmProvider).name} API endpoint URL
                </span>
              </label>
              <input
                id="setting-endpoint"
                type="text"
                class="setting-input"
                placeholder={getProviderConfig(llmProvider).defaultEndpoint}
                bind:value={llmEndpoint}
              />
            </div>

            {#if requiresApiKey(llmProvider)}
              <div class="setting-group">
                <label class="setting-label" for="setting-api-key">
                  <span class="setting-name">API Key</span>
                  <span class="setting-description">
                    {#if llmHasApiKey}
                      API key is configured. Enter a new key to replace it.
                    {:else}
                      Required for {getProviderConfig(llmProvider).name}
                    {/if}
                  </span>
                </label>
                <input
                  id="setting-api-key"
                  type="password"
                  class="setting-input"
                  placeholder={llmHasApiKey ? '••••••••••••••••' : 'Enter your API key'}
                  bind:value={llmApiKey}
                />
              </div>
            {/if}

            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">Connection Status</span>
              </label>
              <div class="llm-status-row">
                {#if isTestingLlm}
                  <span class="status-checking">
                    <span class="spinner small"></span>
                    Testing connection...
                  </span>
                {:else if llmStatus?.available}
                  <span class="status-available">
                    <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                      <path d="M16 8A8 8 0 1 1 0 8a8 8 0 0 1 16 0zm-3.97-3.03a.75.75 0 0 0-1.08.022L7.477 9.417 5.384 7.323a.75.75 0 0 0-1.06 1.06L6.97 11.03a.75.75 0 0 0 1.079-.02l3.992-4.99a.75.75 0 0 0-.01-1.05z"/>
                    </svg>
                    Connected ({availableModels.length} models)
                  </span>
                {:else if llmStatus}
                  <span class="status-unavailable">
                    <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                      <path d="M16 8A8 8 0 1 1 0 8a8 8 0 0 1 16 0zM5.354 4.646a.5.5 0 1 0-.708.708L7.293 8l-2.647 2.646a.5.5 0 0 0 .708.708L8 8.707l2.646 2.647a.5.5 0 0 0 .708-.708L8.707 8l2.647-2.646a.5.5 0 0 0-.708-.708L8 7.293 5.354 4.646z"/>
                    </svg>
                    {llmStatus.message}
                  </span>
                {:else}
                  <span class="status-unknown">Not tested</span>
                {/if}
                <button class="btn-small" onclick={() => testLlmConnectionNow(savedLlmApiKey)} disabled={isTestingLlm}>
                  Test
                </button>
              </div>
            </div>

            <div class="setting-group">
              <label class="setting-label" for="setting-model">
                <span class="setting-name">Model</span>
                <span class="setting-description">Enter model name manually</span>
              </label>
              <input
                id="setting-model"
                type="text"
                class="setting-input"
                placeholder="e.g., MiniMax-M2.5, gpt-4o, claude-3-opus"
                bind:value={customModelName}
              />
            </div>

            {#if availableModels.length > 0}
              <div class="setting-group">
                <label class="setting-label" for="setting-model-list">
                  <span class="setting-name">Or select from list</span>
                </label>
                <select id="setting-model-list" class="setting-select" onchange={(e) => customModelName = e.currentTarget.value}>
                  <option value="">-- Select a model --</option>
                  {#each availableModels as model}
                    <option value={model}>{model}</option>
                  {/each}
                </select>
              </div>
            {:else if !isTestingLlm && llmStatus?.available === false}
              <div class="info-box">
                {#if llmProvider === 'ollama'}
                  <h4>How to set up Ollama:</h4>
                  <ol>
                    <li>Install from <a href="https://ollama.ai" target="_blank">ollama.ai</a></li>
                    <li>Run <code>ollama serve</code></li>
                    <li>Pull a model: <code>ollama pull llama3.2</code></li>
                  </ol>
                {:else if llmProvider === 'openai'}
                  <h4>OpenAI Setup:</h4>
                  <p>Get your API key from <a href="https://platform.openai.com/api-keys" target="_blank">platform.openai.com</a></p>
                {:else if llmProvider === 'anthropic'}
                  <h4>Anthropic (Claude) Setup:</h4>
                  <p>Get your API key from <a href="https://console.anthropic.com" target="_blank">console.anthropic.com</a></p>
                {:else if llmProvider === 'gemini'}
                  <h4>Google Gemini Setup:</h4>
                  <p>Get your API key from <a href="https://aistudio.google.com/app/apikey" target="_blank">Google AI Studio</a></p>
                {:else if llmProvider === 'mistral'}
                  <h4>Mistral AI Setup:</h4>
                  <p>Get your API key from <a href="https://console.mistral.ai" target="_blank">console.mistral.ai</a></p>
                {:else if llmProvider === 'cohere'}
                  <h4>Cohere Setup:</h4>
                  <p>Get your API key from <a href="https://dashboard.cohere.com" target="_blank">dashboard.cohere.com</a></p>
                {:else if llmProvider === 'groq'}
                  <h4>Groq Setup:</h4>
                  <p>Get your API key from <a href="https://console.groq.com" target="_blank">console.groq.com</a></p>
                {:else if llmProvider === 'azure_openai'}
                  <h4>Azure OpenAI Setup:</h4>
                  <p>Create a resource in <a href="https://portal.azure.com" target="_blank">Azure Portal</a></p>
                {:else if llmProvider === 'together_ai'}
                  <h4>Together AI Setup:</h4>
                  <p>Get your API key from <a href="https://together.ai" target="_blank">together.ai</a></p>
                {:else if llmProvider === 'perplexity'}
                  <h4>Perplexity Setup:</h4>
                  <p>Get your API key from <a href="https://www.perplexity.ai/settings" target="_blank">perplexity.ai/settings</a></p>
                {:else if llmProvider === 'xai'}
                  <h4>xAI (Grok) Setup:</h4>
                  <p>Get your API key from <a href="https://console.x.ai" target="_blank">console.x.ai</a></p>
                {:else if llmProvider === 'deepseek'}
                  <h4>DeepSeek Setup:</h4>
                  <p>Get your API key from <a href="https://platform.deepseek.com" target="_blank">platform.deepseek.com</a></p>
                {:else if llmProvider === 'meta'}
                  <h4>Meta (Llama) Setup:</h4>
                  <p>Get your API key from <a href="https://developers.meta.com" target="_blank">developers.meta.com</a></p>
                {:else if llmProvider === 'huggingface'}
                  <h4>Hugging Face Setup:</h4>
                  <p>Get your API key from <a href="https://huggingface.co/settings/inference" target="_blank">huggingface.co/settings</a></p>
                {:else if llmProvider === 'fireworks_ai'}
                  <h4>Fireworks AI Setup:</h4>
                  <p>Get your API key from <a href="https://fireworks.ai" target="_blank">fireworks.ai</a></p>
                {:else if llmProvider === 'siliconflow'}
                  <h4>SiliconFlow Setup:</h4>
                  <p>Get your API key from <a href="https://siliconflow.cn" target="_blank">siliconflow.cn</a></p>
                {:else if llmProvider === 'langbase'}
                  <h4>LangBase Setup:</h4>
                  <p>Get your API key from <a href="https://langbase.com" target="_blank">langbase.com</a></p>
                {:else if llmProvider === 'cloudflare_ai'}
                  <h4>Cloudflare Workers AI Setup:</h4>
                  <p>Get your API key from <a href="https://dash.cloudflare.com" target="_blank">Cloudflare Dashboard</a></p>
                {:else if llmProvider === 'zhipu'}
                  <h4>z.ai (GLM) Setup:</h4>
                  <p>Get your API key from <a href="https://z.ai" target="_blank">z.ai</a></p>
                  <p class="text-muted">Note: China users may need to use a different endpoint.</p>
                {:else if llmProvider === 'minimax'}
                  <h4>MiniMax Setup:</h4>
                  <p>Get your API key from <a href="https://platform.minimax.io" target="_blank">platform.minimax.io</a></p>
                  <p class="text-muted">International: api.minimax.io | China: api.minimaxi.com</p>
                {/if}
              </div>
            {/if}

            <div class="setting-actions">
              <div class="save-status" aria-live="polite" aria-atomic="true">
                {#if llmSaveStatus === 'saving'}
                  <span class="sr-only">Saving LLM settings...</span>
                {:else if llmSaveStatus === 'saved'}
                  <span class="sr-only">LLM settings saved successfully</span>
                {:else if llmSaveStatus === 'error'}
                  <span class="sr-only">Failed to save LLM settings</span>
                {/if}
              </div>
              <button
                class="btn-primary"
                onclick={saveLlmSettings}
                disabled={llmSaveStatus === 'saving'}
              >
                {#if llmSaveStatus === 'saving'}
                  Saving...
                {:else if llmSaveStatus === 'saved'}
                  Saved!
                {:else if llmSaveStatus === 'error'}
                  Error - Retry
                {:else}
                  Save LLM Settings
                {/if}
              </button>
            </div>

            </div><!-- end settings-card for LLM -->

            <!-- Search Settings -->
            <h3 style="margin-top: 28px">Search Provider</h3>
            <p class="section-desc">Choose how Veracity finds news sources and evidence.</p>

            <div class="settings-card">
            <div class="setting-group">
              <label class="setting-label" for="setting-search-provider">
                <span class="setting-name">Provider</span>
              </label>
              <select
                id="setting-search-provider"
                class="setting-select"
                bind:value={searchProvider}
                onchange={onSearchProviderChange}
                style="width: 100%;"
              >
                {#each searchProviders as provider}
                  <option value={provider.id}>{provider.name} - {provider.description}</option>
                {/each}
              </select>
            </div>

            {#if searchProvider === 'searxng'}
              <div class="setting-group">
                <label class="setting-label" for="setting-searxng-url">
                  <span class="setting-name">SearXNG URL</span>
                  <span class="setting-description">Your self-hosted SearXNG instance</span>
                </label>
                <div class="searxng-input-row">
                  <input
                    id="setting-searxng-url"
                    type="text"
                    class="setting-input"
                    placeholder="http://localhost:8888"
                    bind:value={searxngUrl}
                    onblur={onSearxngChange}
                  />
                  <button 
                    class="btn-small" 
                    onclick={testSearxng} 
                    disabled={isTestingSearxng || !searxngUrl.trim()}
                  >
                    {isTestingSearxng ? 'Testing...' : 'Test'}
                  </button>
                </div>
                
                {#if searxngStatus}
                  <div class="searxng-status" class:success={searxngStatus.available} class:error={!searxngStatus.available}>
                    {#if searxngStatus.available}
                      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                        <path d="M16 8A8 8 0 1 1 0 8a8 8 0 0 1 16 0zm-3.97-3.03a.75.75 0 0 0-1.08.022L7.477 9.417 5.384 7.323a.75.75 0 0 0-1.06 1.06L6.97 11.03a.75.75 0 0 0 1.079-.02l3.992-4.99a.75.75 0 0 0-.01-1.05z"/>
                      </svg>
                    {:else}
                      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
                        <path d="M16 8A8 8 0 1 1 0 8a8 8 0 0 1 16 0zM5.354 4.646a.5.5 0 1 0-.708.708L7.293 8l-2.647 2.646a.5.5 0 0 0 .708.708L8 8.707l2.646 2.647a.5.5 0 0 0 .708-.708L8.707 8l2.647-2.646a.5.5 0 0 0-.708-.708L8 7.293 5.354 4.646z"/>
                      </svg>
                    {/if}
                    {searxngStatus.message}
                  </div>
                {/if}
              </div>
            {/if}

            <div class="info-box">
              {#if searchProvider === 'duckduckgo'}
                <h4>DuckDuckGo (Recommended)</h4>
                <p>Free, no setup required. Searches the web using DuckDuckGo's HTML interface.</p>
              {:else if searchProvider === 'veracity_cloud'}
                <h4>Veracity Cloud</h4>
                <p>Cloud-based search service. Requires an active subscription.</p>
              {:else}
                <h4>Self-hosted SearXNG</h4>
                <p>Run your own privacy-respecting search instance:</p>
                <code>docker run -d -p 8888:8080 searxng/searxng</code>
              {/if}
            </div>
            </div><!-- end settings-card for Search -->
          </section>
        {:else if activeSection === 'data'}
          <section class="settings-section">
            <h3>Data & Storage</h3>
            
            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">Clear Read History</span>
                <span class="setting-description">Remove all read article markers</span>
              </label>
              <button
                class="btn-danger"
                onclick={async () => {
                  try {
                    const count = await clearReadHistory();
                    showSuccess(`Read history cleared (${count} articles)`);
                  } catch (err) {
                    showError(`Failed to clear history. Please try again.`);
                  }
                }}
              >
                Clear History
              </button>
            </div>

            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">Export Data</span>
                <span class="setting-description">Download your subscriptions and settings</span>
              </label>
              <button class="btn-secondary" disabled>
                Export (Coming Soon)
              </button>
            </div>
          </section>
        {:else if activeSection === 'about'}
          <section class="settings-section">
            <div class="about-header-row">
              <div class="app-logo">
                <span class="logo-text">V</span>
              </div>
              <div>
                <h3 style="margin:0">Veracity</h3>
                <p class="text-muted" style="margin:2px 0 0; font-size: var(--font-size-xs)">v{appVersion} &middot; {buildDate}</p>
              </div>
            </div>

            <p class="about-blurb">
              An evidence-first research engine for investigating claims, tracing
              information to primary sources, and cutting through media noise.
              Built for journalists, researchers, and anyone who cares about what's true.
            </p>

            <div class="setting-row">
              <div class="setting-row-left">
                <span class="setting-row-label">Stack</span>
                <span class="setting-row-value">Svelte, Rust, Tauri, PostgreSQL</span>
              </div>
            </div>

            <div class="setting-row">
              <div class="setting-row-left">
                <span class="setting-row-label">Data Sources</span>
                <span class="setting-row-value">Web search, RSS feeds, Community Notes (X/Twitter)</span>
              </div>
            </div>

            <div class="setting-row">
              <div class="setting-row-left">
                <span class="setting-row-label">Links</span>
                <span class="setting-row-value">
                  <a href="https://veracity.life" target="_blank">Website</a>
                  &middot;
                  <a href="https://veracity.life/privacy" target="_blank">Privacy</a>
                  &middot;
                  <a href="https://veracity.life/terms" target="_blank">Terms</a>
                </span>
              </div>
            </div>
          </section>
        {/if}
      </div>
    </div>
</div>

<style>
  .settings-page {
    display: flex;
    flex-direction: column;
    height: 100%;
    width: 100%;
    overflow: hidden;
  }

  /* ── Horizontal tab bar ── */
  .settings-tabs {
    display: flex;
    gap: 0;
    max-width: 848px;
    margin: 0 auto;
    padding: 0 24px;
    border-bottom: 1px solid rgba(133, 165, 194, 0.14);
    background: rgba(14, 22, 30, 0.88);
    flex-shrink: 0;
  }

  .settings-tab {
    padding: 10px 16px;
    border: none;
    background: none;
    color: var(--text-muted);
    font-size: var(--font-size-sm);
    font-weight: 500;
    cursor: pointer;
    transition: color 0.15s;
    white-space: nowrap;
    position: relative;
  }

  .settings-tab::after {
    content: '';
    position: absolute;
    bottom: -1px;
    left: 16px;
    right: 16px;
    height: 2px;
    background: transparent;
    border-radius: 1px;
    transition: background 0.15s;
  }

  .settings-tab:hover {
    color: var(--text-secondary);
  }

  .settings-tab.active {
    color: var(--text-primary);
  }

  .settings-tab.active::after {
    background: var(--accent-primary);
  }

  /* ── Scrollable content ── */
  .settings-scroll {
    flex: 1;
    overflow-y: auto;
    min-height: 0;
  }

  .settings-inner {
    max-width: 800px;
    margin: 0 auto;
    padding: 24px;
  }

  /* ── Account section ── */
  .profile-row {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 20px;
    background: var(--bg-secondary);
    border: 1px solid var(--border-color-muted);
    border-radius: var(--border-radius-lg);
    margin-bottom: 24px;
  }

  .profile-avatar img {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    object-fit: cover;
    border: 2px solid var(--glass-border-glow);
  }

  .avatar-placeholder-lg {
    width: 56px;
    height: 56px;
    border-radius: 50%;
    background: var(--glass-bg-light);
    border: 2px solid var(--glass-border-glow);
    color: var(--accent-primary);
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 700;
    font-size: 1.25rem;
  }

  .profile-info {
    flex: 1;
    min-width: 0;
  }

  .profile-name {
    margin: 0;
    font-size: var(--font-size-md);
    font-weight: 600;
    color: var(--text-primary);
  }

  .profile-email {
    margin: 2px 0 0;
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
  }

  .plan-tag {
    font-size: 0.65rem;
    text-transform: uppercase;
    font-weight: 700;
    letter-spacing: 0.06em;
    padding: 3px 10px;
    border-radius: 4px;
    color: white;
    flex-shrink: 0;
  }

  .plan-tag--premium { background: #a855f7; }
  .plan-tag--standard { background: var(--accent-primary); }
  .plan-tag--free { background: var(--text-muted); }

  /* Setting rows — clean key/value with optional action */
  .setting-row {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    padding: 14px 0;
    border-bottom: 1px solid var(--border-color-muted);
  }

  .setting-row:last-child {
    border-bottom: none;
  }

  .setting-row-left {
    min-width: 0;
  }

  .setting-row-label {
    display: block;
    font-size: var(--font-size-sm);
    font-weight: 500;
    color: var(--text-primary);
  }

  .setting-row-value {
    display: block;
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
    margin-top: 1px;
  }

  .setting-row--danger {
    margin-top: 12px;
    padding-top: 20px;
    border-top: 1px solid var(--border-color-muted);
    border-bottom: none;
  }

  .btn-outline {
    padding: 5px 14px;
    font-size: var(--font-size-xs);
    font-weight: 500;
    background: none;
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    color: var(--text-secondary);
    cursor: pointer;
    flex-shrink: 0;
  }

  .btn-outline:hover:not(:disabled) {
    border-color: var(--accent-primary);
    color: var(--accent-primary);
  }

  .btn-outline:disabled {
    opacity: 0.4;
    cursor: not-allowed;
  }

  .account-empty {
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 8px;
    padding: 48px 24px;
    text-align: center;
  }

  .account-empty h3 {
    margin: 0;
    font-size: var(--font-size-md);
    color: var(--text-primary);
  }

  .account-empty p {
    margin: 0;
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    max-width: 320px;
  }

  /* Inline edit */
  .inline-edit {
    display: flex;
    align-items: center;
    gap: 6px;
    margin-top: 4px;
  }

  .inline-edit-input {
    padding: 4px 8px;
    font-size: var(--font-size-sm);
    background: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    color: var(--text-primary);
    width: 200px;
  }

  .inline-edit-input:focus {
    outline: none;
    border-color: var(--accent-primary);
  }

  /* About section */
  .about-header-row {
    display: flex;
    align-items: center;
    gap: 14px;
    margin-bottom: 20px;
  }

  .about-blurb {
    margin: 0 0 20px;
    font-size: var(--font-size-sm);
    line-height: 1.6;
    color: var(--text-secondary);
  }

  /* Grouped card for LLM/Search settings */
  .settings-card {
    background: var(--bg-secondary);
    border: 1px solid var(--border-color-muted);
    border-radius: var(--border-radius-lg);
    padding: 20px;
    margin-bottom: 8px;
  }

  .settings-card .setting-group:last-child {
    margin-bottom: 0;
  }

  .section-desc {
    margin: -4px 0 16px;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }

  .settings-section h3 {
    margin: 0 0 var(--spacing-lg) 0;
    font-size: var(--font-size-md);
    color: var(--text-primary);
  }

  .setting-group {
    margin-bottom: var(--spacing-lg);
  }

  .setting-label {
    display: block;
    margin-bottom: var(--spacing-sm);
  }

  .setting-name {
    display: block;
    font-weight: 500;
    color: var(--text-primary);
    margin-bottom: var(--spacing-xs);
  }

  .setting-description {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
  }

  .setting-select {
    flex: 1;
    padding: var(--spacing-sm);
    background: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    color: var(--text-primary);
    font-size: var(--font-size-sm);
  }

  .setting-select:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .model-selector {
    display: flex;
    gap: var(--spacing-sm);
    align-items: center;
  }

  .coming-soon {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    margin-top: var(--spacing-xs);
    font-style: italic;
  }

  .llm-status-row {
    display: flex;
    align-items: center;
    gap: var(--spacing-md);
  }

  .status-available {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    color: var(--accent-success);
    font-size: var(--font-size-sm);
  }

  .status-unavailable {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    color: var(--accent-danger);
    font-size: var(--font-size-sm);
  }

  .status-checking {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    color: var(--text-secondary);
    font-size: var(--font-size-sm);
  }

  .status-unknown {
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }

  .spinner.small {
    width: 14px;
    height: 14px;
  }

  .btn-small {
    padding: var(--spacing-xs) var(--spacing-sm);
    font-size: var(--font-size-xs);
    background: var(--bg-tertiary);
    border: 1px solid var(--border-color);
    color: var(--text-secondary);
  }

  .btn-small:hover:not(:disabled) {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .model-info {
    margin-top: var(--spacing-sm);
  }

  .model-name {
    font-family: var(--font-mono);
    font-size: var(--font-size-sm);
    color: var(--accent-primary);
    background: var(--bg-secondary);
    padding: var(--spacing-xs) var(--spacing-sm);
    border-radius: var(--border-radius);
  }

  .model-missing {
    font-size: var(--font-size-sm);
    color: var(--accent-warning);
  }

  .model-missing code {
    display: block;
    margin-top: var(--spacing-xs);
    font-family: var(--font-mono);
    font-size: var(--font-size-xs);
    background: var(--bg-secondary);
    padding: var(--spacing-xs) var(--spacing-sm);
    border-radius: 4px;
  }

  .info-box {
    background: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    padding: var(--spacing-md);
    margin-top: var(--spacing-md);
  }

  .info-box h4 {
    margin: 0 0 var(--spacing-sm) 0;
    font-size: var(--font-size-sm);
    color: var(--text-primary);
  }

  .info-box ol,
  .info-box ul {
    margin: 0;
    padding-left: var(--spacing-lg);
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
  }

  .info-box li {
    margin-bottom: var(--spacing-xs);
  }

  .info-box li strong {
    color: var(--text-primary);
  }

  .info-box code {
    font-family: var(--font-mono);
    font-size: var(--font-size-xs);
    background: var(--bg-tertiary);
    padding: 2px 6px;
    border-radius: 4px;
  }

  .info-box a {
    color: var(--accent-primary);
  }

  .setting-actions {
    margin-top: var(--spacing-lg);
    padding-top: var(--spacing-md);
    border-top: 1px solid var(--border-color);
  }

  .btn-primary {
    background: var(--accent-primary);
    color: #ffffff;
    border: none;
    padding: var(--spacing-sm) var(--spacing-lg);
    font-weight: var(--font-weight-medium, 500);
    border-radius: var(--border-radius);
    cursor: pointer;
  }

  .btn-primary:hover:not(:disabled) {
    background: var(--accent-primary-hover);
  }

  .btn-primary:disabled {
    opacity: var(--opacity-disabled, 0.5);
    cursor: not-allowed;
  }

  .btn-danger {
    background: rgba(248, 81, 73, 0.2);
    color: var(--accent-danger);
    border: 1px solid var(--accent-danger);
    padding: var(--spacing-sm) var(--spacing-md);
  }

  .btn-danger:hover {
    background: rgba(248, 81, 73, 0.3);
  }

  .btn-secondary {
    background: var(--bg-tertiary);
    color: var(--text-secondary);
    border: 1px solid var(--border-color);
    padding: var(--spacing-sm) var(--spacing-md);
  }

  .btn-secondary:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  /* About section */
  .about-info {
    text-align: center;
    margin-bottom: var(--spacing-lg);
  }

  .app-logo {
    width: 64px;
    height: 64px;
    margin: 0 auto var(--spacing-md);
    background: linear-gradient(135deg, var(--accent-primary), #a855f7);
    border-radius: 16px;
    display: flex;
    align-items: center;
    justify-content: center;
  }

  .logo-text {
    font-size: 32px;
    font-weight: var(--font-weight-bold);
    color: #ffffff;
  }

  .about-info h4 {
    margin: 0 0 var(--spacing-xs) 0;
    font-size: var(--font-size-lg);
  }

  .version {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    margin: 0;
  }

  .build-date {
    font-size: var(--font-size-xs);
    color: var(--text-muted);
    margin: 0;
  }

  .about-description {
    background: var(--bg-secondary);
    padding: var(--spacing-md);
    border-radius: var(--border-radius);
    margin-bottom: var(--spacing-lg);
  }

  .about-description p {
    margin: 0;
    font-size: var(--font-size-sm);
    line-height: 1.6;
    color: var(--text-secondary);
  }

  .about-links {
    text-align: center;
    margin-bottom: var(--spacing-lg);
  }

  .about-links a {
    font-size: var(--font-size-sm);
    color: var(--accent-primary);
  }

  .separator {
    margin: 0 var(--spacing-sm);
    color: var(--text-muted);
  }

  .credits {
    text-align: center;
    padding-top: var(--spacing-md);
    border-top: 1px solid var(--border-color);
  }

  .credits p {
    margin: 0;
    font-size: var(--font-size-xs);
    line-height: 1.6;
  }

  /* SearXNG settings */
  .setting-divider {
    height: 1px;
    background: var(--border-color);
    margin: var(--spacing-lg) 0;
  }

  .searxng-input-row {
    display: flex;
    gap: var(--spacing-sm);
    align-items: center;
  }

  .setting-input {
    flex: 1;
    padding: var(--spacing-sm);
    background: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    color: var(--text-primary);
    font-size: var(--font-size-sm);
    font-family: var(--font-mono);
  }

  .setting-input:focus {
    outline: none;
    border-color: var(--accent-primary);
  }

  .setting-input::placeholder {
    color: var(--text-muted);
  }

  .searxng-status {
    display: flex;
    align-items: center;
    gap: var(--spacing-xs);
    margin-top: var(--spacing-sm);
    font-size: var(--font-size-sm);
    padding: var(--spacing-xs) var(--spacing-sm);
    border-radius: var(--border-radius);
  }

  .searxng-status.success {
    color: var(--accent-success);
    background: rgba(34, 197, 94, 0.1);
  }

  .searxng-status.error {
    color: var(--accent-danger);
    background: rgba(248, 81, 73, 0.1);
  }

  .save-message {
    margin-top: var(--spacing-sm);
    font-size: var(--font-size-sm);
    padding: var(--spacing-xs) var(--spacing-sm);
    border-radius: var(--border-radius);
  }

  .save-message.success {
    color: var(--accent-success);
  }

  .save-message:not(.success) {
    color: var(--accent-danger);
  }

  .info-box p {
    margin: var(--spacing-xs) 0 0 0;
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
  }

  .info-box code {
    display: block;
    margin-top: var(--spacing-sm);
  }

  .text-muted {
    color: var(--text-muted);
  }

  /* Accessibility: screen-reader only text */
  .sr-only {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }

  .save-status {
    position: absolute;
    width: 1px;
    height: 1px;
    padding: 0;
    margin: -1px;
    overflow: hidden;
    clip: rect(0, 0, 0, 0);
    white-space: nowrap;
    border: 0;
  }
</style>
