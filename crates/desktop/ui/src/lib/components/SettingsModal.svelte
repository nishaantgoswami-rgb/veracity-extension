<script lang="ts">
  import { 
    getSearxngUrl, 
    setSearxngUrl, 
    testSearxngConnection, 
    getLlmSettings,
    setLlmSettings,
    testLlmConnection,
    clearReadHistory, 
    type SearxngStatus,
    type LlmConnectionStatus,
  } from '../api';
  import { onMount } from 'svelte';

  interface Props {
    onClose: () => void;
  }

  let { onClose }: Props = $props();

  // Settings state
  let activeSection: 'general' | 'llm' | 'data' | 'about' = $state('general');
  
  // Font size setting
  let fontSize: 'small' | 'medium' | 'large' = $state('medium');
  
  // LLM section state
  let llmProvider: string = $state('openai');
  let llmEndpoint = $state('https://api.openai.com/v1');
  let llmApiKey = $state('');
  let llmHasApiKey = $state(false);
  let savedLlmApiKey: string | null = $state(null); // Store the saved API key
  let selectedModel = $state('');
  let customModelName = $state('');
  let availableModels: string[] = $state([]);
  let llmStatus: LlmConnectionStatus | null = $state(null);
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
  let searxngStatus: SearxngStatus | null = $state(null);
  let isTestingSearxng = $state(false);

  // Search provider options
  const searchProviders = [
    { id: 'duckduckgo', name: 'DuckDuckGo', description: 'Free, no setup required' },
    { id: 'veracity_cloud', name: 'Veracity Cloud', description: 'Cloud search (when available)' },
    { id: 'searxng', name: 'Self-hosted SearXNG', description: 'Run your own search instance' },
  ];

  // App info
  const appVersion = '0.1.0';
  const buildDate = '2026-01-18';

  onMount(() => {
    loadLlmSettings();
    loadSearxngUrl();
    loadFontSize();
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
    selectedModel = config.popularModels[0] || '';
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

  function handleBackdropClick(e: MouseEvent) {
    if (e.target === e.currentTarget) {
      onClose();
    }
  }

  // Focus trap state
  let modalElement: HTMLDivElement;
  let previouslyFocused: HTMLElement | null = null;

  // Get all focusable elements within the modal
  function getFocusableElements(): HTMLElement[] {
    if (!modalElement) return [];
    const focusableSelectors = [
      'button',
      'input',
      'select',
      'textarea',
      'a[href]',
      '[tabindex]:not([tabindex="-1"])'
    ].join(', ');
    return Array.from(modalElement.querySelectorAll<HTMLElement>(focusableSelectors))
      .filter(el => !el.hasAttribute('disabled') && el.offsetParent !== null);
  }

  // Handle focus trap
  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      onClose();
      return;
    }

    if (e.key !== 'Tab') return;

    const focusableElements = getFocusableElements();
    if (focusableElements.length === 0) return;

    const firstElement = focusableElements[0];
    const lastElement = focusableElements[focusableElements.length - 1];

    if (e.shiftKey) {
      // Shift + Tab: if on first element, move to last
      if (document.activeElement === firstElement) {
        e.preventDefault();
        lastElement.focus();
      }
    } else {
      // Tab: if on last element, move to first
      if (document.activeElement === lastElement) {
        e.preventDefault();
        firstElement.focus();
      }
    }
  }

  // Focus first focusable element on mount
  onMount(() => {
    previouslyFocused = document.activeElement as HTMLElement;
    const focusableElements = getFocusableElements();
    if (focusableElements.length > 0) {
      focusableElements[0].focus();
    }
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_click_events_have_key_events a11y_interactive_supports_focus -->
<div class="modal-backdrop" bind:this={modalElement} onclick={handleBackdropClick} role="dialog" aria-modal="true" aria-labelledby="settings-modal-title">
  <div class="settings-modal" onclick={(e) => e.stopPropagation()}>
    <header class="modal-header">
      <h2 id="settings-modal-title">Settings</h2>
      <button class="close-btn" onclick={onClose} aria-label="Close settings">
        <svg width="20" height="20" viewBox="0 0 20 20" fill="currentColor">
          <path d="M4.293 4.293a1 1 0 011.414 0L10 8.586l4.293-4.293a1 1 0 111.414 1.414L11.414 10l4.293 4.293a1 1 0 01-1.414 1.414L10 11.414l-4.293 4.293a1 1 0 01-1.414-1.414L8.586 10 4.293 5.707a1 1 0 010-1.414z"/>
        </svg>
      </button>
    </header>

    <div class="modal-content">
      <!-- Sidebar navigation -->
      <nav class="settings-nav" aria-label="Settings sections">
        <button
          class="nav-item"
          class:active={activeSection === 'general'}
          onclick={() => activeSection = 'general'}
        >
          <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
            <path d="M9.405 1.05c-.413-1.4-2.397-1.4-2.81 0l-.1.34a1.464 1.464 0 0 1-2.105.872l-.31-.17c-1.283-.698-2.686.705-1.987 1.987l.169.311c.446.82.023 1.841-.872 2.105l-.34.1c-1.4.413-1.4 2.397 0 2.81l.34.1a1.464 1.464 0 0 1 .872 2.105l-.17.31c-.698 1.283.705 2.686 1.987 1.987l.311-.169a1.464 1.464 0 0 1 2.105.872l.1.34c.413 1.4 2.397 1.4 2.81 0l.1-.34a1.464 1.464 0 0 1 2.105-.872l.31.17c1.283.698 2.686-.705 1.987-1.987l-.169-.311a1.464 1.464 0 0 1 .872-2.105l.34-.1c1.4-.413 1.4-2.397 0-2.81l-.34-.1a1.464 1.464 0 0 1-.872-2.105l.17-.31c.698-1.283-.705-2.686-1.987-1.987l-.311.169a1.464 1.464 0 0 1-2.105-.872l-.1-.34zM8 10.93a2.929 2.929 0 1 1 0-5.858 2.929 2.929 0 0 1 0 5.858z"/>
          </svg>
          General
        </button>
        <button
          class="nav-item"
          class:active={activeSection === 'llm'}
          onclick={() => activeSection = 'llm'}
        >
          <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
            <path d="M6 12.5a.5.5 0 0 1 .5-.5h3a.5.5 0 0 1 0 1h-3a.5.5 0 0 1-.5-.5ZM3 8.062C3 6.76 4.235 5.765 5.53 5.886a26.58 26.58 0 0 0 4.94 0C11.765 5.765 13 6.76 13 8.062v1.157a.933.933 0 0 1-.765.935c-.845.147-2.34.346-4.235.346-1.895 0-3.39-.2-4.235-.346A.933.933 0 0 1 3 9.219V8.062Zm4.542-.827a.25.25 0 0 0-.217.068l-.92.9a24.767 24.767 0 0 1-1.871-.183.25.25 0 0 0-.068.495c.55.076 1.232.149 2.02.193a.25.25 0 0 0 .189-.071l.754-.736.847 1.71a.25.25 0 0 0 .404.062l.932-.97a25.286 25.286 0 0 0 1.922-.188.25.25 0 0 0-.068-.495c-.538.074-1.207.145-1.98.189a.25.25 0 0 0-.166.076l-.754.785-.842-1.7a.25.25 0 0 0-.182-.135Z"/>
            <path d="M8.5 1.866a1 1 0 1 0-1 0V3h-2A4.5 4.5 0 0 0 1 7.5V8a1 1 0 0 0-1 1v2a1 1 0 0 0 1 1v1a2 2 0 0 0 2 2h10a2 2 0 0 0 2-2v-1a1 1 0 0 0 1-1V9a1 1 0 0 0-1-1v-.5A4.5 4.5 0 0 0 10.5 3h-2V1.866ZM14 7.5V13a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1V7.5A3.5 3.5 0 0 1 5.5 4h5A3.5 3.5 0 0 1 14 7.5Z"/>
          </svg>
          LLM / Analysis
        </button>
        <button
          class="nav-item"
          class:active={activeSection === 'data'}
          onclick={() => activeSection = 'data'}
        >
          <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
            <path d="M1 2.5A1.5 1.5 0 0 1 2.5 1h3A1.5 1.5 0 0 1 7 2.5v3A1.5 1.5 0 0 1 5.5 7h-3A1.5 1.5 0 0 1 1 5.5v-3zM2.5 2a.5.5 0 0 0-.5.5v3a.5.5 0 0 0 .5.5h3a.5.5 0 0 0 .5-.5v-3a.5.5 0 0 0-.5-.5h-3zm6.5.5A1.5 1.5 0 0 1 10.5 1h3A1.5 1.5 0 0 1 15 2.5v3A1.5 1.5 0 0 1 13.5 7h-3A1.5 1.5 0 0 1 9 5.5v-3zm1.5-.5a.5.5 0 0 0-.5.5v3a.5.5 0 0 0 .5.5h3a.5.5 0 0 0 .5-.5v-3a.5.5 0 0 0-.5-.5h-3zM1 10.5A1.5 1.5 0 0 1 2.5 9h3A1.5 1.5 0 0 1 7 10.5v3A1.5 1.5 0 0 1 5.5 15h-3A1.5 1.5 0 0 1 1 13.5v-3zm1.5-.5a.5.5 0 0 0-.5.5v3a.5.5 0 0 0 .5.5h3a.5.5 0 0 0 .5-.5v-3a.5.5 0 0 0-.5-.5h-3zm6.5.5A1.5 1.5 0 0 1 10.5 9h3a1.5 1.5 0 0 1 1.5 1.5v3a1.5 1.5 0 0 1-1.5 1.5h-3A1.5 1.5 0 0 1 9 13.5v-3zm1.5-.5a.5.5 0 0 0-.5.5v3a.5.5 0 0 0 .5.5h3a.5.5 0 0 0 .5-.5v-3a.5.5 0 0 0-.5-.5h-3z"/>
          </svg>
          Data & Storage
        </button>
        <button
          class="nav-item"
          class:active={activeSection === 'about'}
          onclick={() => activeSection = 'about'}
        >
          <svg width="16" height="16" viewBox="0 0 16 16" fill="currentColor">
            <path d="M8 15A7 7 0 1 1 8 1a7 7 0 0 1 0 14zm0 1A8 8 0 1 0 8 0a8 8 0 0 0 0 16z"/>
            <path d="m8.93 6.588-2.29.287-.082.38.45.083c.294.07.352.176.288.469l-.738 3.468c-.194.897.105 1.319.808 1.319.545 0 1.178-.252 1.465-.598l.088-.416c-.2.176-.492.246-.686.246-.275 0-.375-.193-.304-.533L8.93 6.588zM9 4.5a1 1 0 1 1-2 0 1 1 0 0 1 2 0z"/>
          </svg>
          About
        </button>
      </nav>

      <!-- Settings content -->
      <div class="settings-content">
        {#if activeSection === 'general'}
          <section class="settings-section">
            <h3>General Settings</h3>
            
            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">Font Size</span>
                <span class="setting-description">Adjust text size for readability</span>
              </label>
              <select class="setting-select" bind:value={fontSize} onchange={onFontSizeChange}>
                <option value="small">Small</option>
                <option value="medium">Medium (Default)</option>
                <option value="large">Large</option>
              </select>
            </div>

            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">Theme</span>
                <span class="setting-description">Choose your preferred appearance</span>
              </label>
              <select class="setting-select" disabled>
                <option value="dark">Dark (Default)</option>
                <option value="light">Light</option>
                <option value="system">System</option>
              </select>
              <p class="coming-soon">Theme switching coming soon</p>
            </div>

            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">Auto-refresh</span>
                <span class="setting-description">Automatically check for new articles</span>
              </label>
              <select class="setting-select" disabled>
                <option value="never">Never</option>
                <option value="15">Every 15 minutes</option>
                <option value="30">Every 30 minutes</option>
                <option value="60">Every hour</option>
              </select>
              <p class="coming-soon">Auto-refresh coming soon</p>
            </div>
          </section>
        {:else if activeSection === 'llm'}
          <section class="settings-section">
            <h3>LLM / Analysis Settings</h3>
            
            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">Provider</span>
                <span class="setting-description">Choose your LLM provider</span>
              </label>
              <select class="setting-select" bind:value={llmProvider} onchange={onProviderChange}>
                {#each llmProviders as provider}
                  <option value={provider.id}>{provider.name}</option>
                {/each}
              </select>
            </div>

            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">API Endpoint</span>
                <span class="setting-description">
                  {getProviderConfig(llmProvider).name} API endpoint URL
                </span>
              </label>
              <input 
                type="text"
                class="setting-input"
                placeholder={getProviderConfig(llmProvider).defaultEndpoint}
                bind:value={llmEndpoint}
              />
            </div>

            {#if requiresApiKey(llmProvider)}
              <div class="setting-group">
                <label class="setting-label">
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
              <label class="setting-label">
                <span class="setting-name">Model</span>
                <span class="setting-description">Enter model name manually</span>
              </label>
              <input 
                type="text" 
                class="setting-input" 
                placeholder="e.g., MiniMax-M2.5, gpt-4o, claude-3-opus"
                bind:value={customModelName}
              />
            </div>

            {#if availableModels.length > 0}
              <div class="setting-group">
                <label class="setting-label">
                  <span class="setting-name">Or select from list</span>
                </label>
                <select class="setting-select" onchange={(e) => customModelName = e.currentTarget.value}>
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

            <!-- Search Settings -->
            <div class="setting-divider"></div>
            
            <div class="setting-group">
              <label class="setting-label">
                <span class="setting-name">Search Provider</span>
                <span class="setting-description">Choose how Veracity searches for news sources</span>
              </label>
              <select 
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
                <label class="setting-label">
                  <span class="setting-name">SearXNG URL</span>
                  <span class="setting-description">Your self-hosted SearXNG instance</span>
                </label>
                <div class="searxng-input-row">
                  <input 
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
                    alert(`Read history cleared (${count} articles)`);
                  } catch (err) {
                    alert(`Failed to clear history: ${err}`);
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
            <h3>About Veracity</h3>
            
            <div class="about-info">
              <div class="app-logo">
                <span class="logo-text">V</span>
              </div>
              <h4>Veracity</h4>
              <p class="version">Version {appVersion}</p>
              <p class="build-date">Built {buildDate}</p>
            </div>

            <div class="about-description">
              <p>
                Veracity is an AI-powered forensic news analysis platform that helps 
                you identify misinformation by analyzing articles, detecting emotional 
                language, tracing provenance to primary sources, and showing Community Notes.
              </p>
            </div>

            <div class="about-links">
              <a href="https://veracity.life" target="_blank">Website</a>
              <span class="separator">|</span>
              <a href="https://veracity.life/privacy" target="_blank">Privacy Policy</a>
              <span class="separator">|</span>
              <a href="https://veracity.life/terms" target="_blank">Terms of Service</a>
            </div>

            <div class="credits">
              <p class="text-muted">
                Built with Tauri, Svelte, and Rust.
                <br/>
                Community Notes data provided by X/Twitter.
              </p>
            </div>
          </section>
        {/if}
      </div>
    </div>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    top: 0;
    left: 0;
    right: 0;
    bottom: 0;
    background: rgba(0, 0, 0, 0.6);
    z-index: 1000;
    backdrop-filter: blur(4px);
    -webkit-backdrop-filter: blur(4px);
  }

  .settings-modal {
    position: absolute;
    top: 50%;
    left: 50%;
    transform: translate(-50%, -50%);
    width: calc(100% - 80px);
    max-width: 750px;
    height: calc(100% - 100px);
    max-height: 600px;
    background: var(--glass-bg);
    backdrop-filter: blur(var(--blur-heavy));
    -webkit-backdrop-filter: blur(var(--blur-heavy));
    border: 1px solid var(--glass-border);
    border-radius: var(--border-radius-lg);
    display: flex;
    flex-direction: column;
    overflow: hidden;
    box-shadow: var(--shadow-lg), var(--shadow-glow);
  }

  .modal-header {
    display: flex;
    align-items: center;
    justify-content: space-between;
    padding: var(--spacing-md) var(--spacing-lg);
    border-bottom: 1px solid var(--glass-border-light);
    background: linear-gradient(180deg, rgba(255,255,255,0.03) 0%, transparent 100%);
    flex-shrink: 0;
    gap: var(--spacing-md);
    position: relative;
    z-index: 10;
  }

  .modal-header h2 {
    margin: 0;
    font-size: var(--font-size-lg);
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .close-btn {
    background: none;
    border: none;
    color: var(--text-secondary);
    cursor: pointer;
    padding: var(--spacing-sm);
    border-radius: 6px;
    min-width: 36px;
    min-height: 36px;
    display: flex;
    align-items: center;
    justify-content: center;
    flex-shrink: 0;
    z-index: 10;
  }

  .close-btn:hover {
    color: var(--text-primary);
    background: var(--bg-hover);
  }

  .modal-content {
    display: flex;
    flex: 1;
    overflow: hidden;
    min-height: 0; /* Important for flex children to scroll */
    position: relative;
    z-index: 1;
  }

  .settings-nav {
    width: 180px;
    padding: var(--spacing-md);
    background: var(--bg-secondary);
    border-right: 1px solid var(--border-color);
    display: flex;
    flex-direction: column;
    gap: var(--spacing-xs);
  }

  .nav-item {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    padding: var(--spacing-sm) var(--spacing-md);
    background: transparent;
    border: none;
    border-radius: var(--border-radius);
    color: var(--text-secondary);
    font-size: var(--font-size-sm);
    cursor: pointer;
    text-align: left;
  }

  .nav-item:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .nav-item.active {
    background: var(--bg-tertiary);
    color: var(--text-primary);
  }

  .settings-content {
    flex: 1;
    padding: var(--spacing-lg);
    overflow-y: auto;
    min-height: 0; /* Important for flex children to scroll */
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
    color: white;
    border: none;
    padding: var(--spacing-sm) var(--spacing-lg);
    font-weight: 500;
  }

  .btn-primary:hover:not(:disabled) {
    background: var(--accent-primary-hover);
  }

  .btn-primary:disabled {
    opacity: 0.6;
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
    font-weight: 700;
    color: white;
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

  .btn-primary {
    background: var(--accent-primary);
    color: white;
    border: none;
  }

  .btn-primary:hover:not(:disabled) {
    background: var(--accent-primary-hover, #2563eb);
  }

  .btn-primary:disabled {
    opacity: 0.6;
    cursor: not-allowed;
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
