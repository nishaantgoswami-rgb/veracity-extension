<script lang="ts">
  import { login, loginWithGoogle, isAuthenticated } from '../stores/auth';
  import { onMount } from 'svelte';

  // Props
  let { onClose }: { onClose: () => void } = $props();

  // State
  let isLoading = $state(false);
  let error = $state<string | null>(null);
  let modalElement: HTMLDivElement;
  let previouslyFocused: HTMLElement | null = null;

  // Close modal when authentication succeeds
  $effect(() => {
    if ($isAuthenticated) {
      console.log('Auth successful, closing login modal');
      onClose();
    }
  });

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

  async function handleGoogleLogin() {
    isLoading = true;
    error = null;
    try {
      await loginWithGoogle();
      // Desktop: waits for OAuth callback event, then closes modal via $effect
      // Web: Redirects to Zitadel, page will reload after auth
    } catch (err) {
      error = err instanceof Error ? err.message : 'Login failed';
      isLoading = false;
    }
  }

  async function handleEmailLogin() {
    isLoading = true;
    error = null;
    try {
      await login();
      // Desktop: waits for OAuth callback event, then closes modal via $effect
      // Web: Redirects to Zitadel login page
    } catch (err) {
      error = err instanceof Error ? err.message : 'Login failed';
      isLoading = false;
    }
  }

  function handleBackdropClick(e: MouseEvent) {
    if (e.target === e.currentTarget) {
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="modal-backdrop"
  bind:this={modalElement}
  onclick={handleBackdropClick}
  role="dialog"
  aria-modal="true"
  aria-labelledby="login-modal-title"
>
  <div class="modal">
    <button class="close-btn" onclick={onClose} aria-label="Close">
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M18 6L6 18M6 6l12 12" />
      </svg>
    </button>

    <div class="modal-header">
      <h2 id="login-modal-title">Sign in to Veracity</h2>
      <p class="subtitle">Sync your settings across devices and unlock premium features</p>
    </div>

    {#if error}
      <div class="error-message" role="alert" aria-live="polite">
        {error}
      </div>
    {/if}

    {#if isLoading}
      <div class="loading-status" aria-live="polite" aria-atomic="true">
        <span class="sr-only">Redirecting to login...</span>
      </div>
    {/if}

    <div class="login-options">
      <button
        class="oauth-btn google"
        onclick={handleGoogleLogin}
        disabled={isLoading}
      >
        <svg width="20" height="20" viewBox="0 0 24 24">
          <path fill="#4285F4" d="M22.56 12.25c0-.78-.07-1.53-.2-2.25H12v4.26h5.92c-.26 1.37-1.04 2.53-2.21 3.31v2.77h3.57c2.08-1.92 3.28-4.74 3.28-8.09z"/>
          <path fill="#34A853" d="M12 23c2.97 0 5.46-.98 7.28-2.66l-3.57-2.77c-.98.66-2.23 1.06-3.71 1.06-2.86 0-5.29-1.93-6.16-4.53H2.18v2.84C3.99 20.53 7.7 23 12 23z"/>
          <path fill="#FBBC05" d="M5.84 14.09c-.22-.66-.35-1.36-.35-2.09s.13-1.43.35-2.09V7.07H2.18C1.43 8.55 1 10.22 1 12s.43 3.45 1.18 4.93l2.85-2.22.81-.62z"/>
          <path fill="#EA4335" d="M12 5.38c1.62 0 3.06.56 4.21 1.64l3.15-3.15C17.45 2.09 14.97 1 12 1 7.7 1 3.99 3.47 2.18 7.07l3.66 2.84c.87-2.6 3.3-4.53 6.16-4.53z"/>
        </svg>
        Continue with Google
      </button>

      <div class="divider">
        <span>or</span>
      </div>

      <button
        class="email-btn"
        onclick={handleEmailLogin}
        disabled={isLoading}
      >
        <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <rect x="2" y="4" width="20" height="16" rx="2" />
          <path d="M22 6L12 13L2 6" />
        </svg>
        {#if isLoading}
          Redirecting...
        {:else}
          Continue with Email
        {/if}
      </button>
    </div>

    <p class="terms">
      By signing in, you agree to our <a href="https://veracity.life/terms" target="_blank">Terms of Service</a>
      and <a href="https://veracity.life/privacy" target="_blank">Privacy Policy</a>.
    </p>
  </div>
</div>

<style>
  .modal-backdrop {
    position: fixed;
    inset: 0;
    background: rgba(0, 0, 0, 0.6);
    display: flex;
    align-items: center;
    justify-content: center;
    z-index: 1000;
    backdrop-filter: blur(4px);
  }

  .modal {
    background: var(--color-surface);
    border-radius: 12px;
    padding: 32px;
    max-width: 400px;
    width: 90%;
    position: relative;
    box-shadow: 0 20px 40px rgba(0, 0, 0, 0.4);
  }

  .close-btn {
    position: absolute;
    top: 16px;
    right: 16px;
    background: none;
    border: none;
    color: var(--color-text-muted);
    cursor: pointer;
    padding: 4px;
    border-radius: 4px;
  }

  .close-btn:hover {
    color: var(--color-text);
    background: var(--color-surface-hover);
  }

  .modal-header {
    text-align: center;
    margin-bottom: 24px;
  }

  .modal-header h2 {
    margin: 0 0 8px 0;
    font-size: 1.5rem;
    color: var(--color-text);
  }

  .subtitle {
    color: var(--color-text-muted);
    font-size: 0.9rem;
    margin: 0;
  }

  .error-message {
    background: rgba(248, 81, 73, 0.1);
    border: 1px solid rgba(248, 81, 73, 0.3);
    color: #f85149;
    padding: 12px;
    border-radius: 8px;
    margin-bottom: 16px;
    font-size: 0.9rem;
  }

  .login-options {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .oauth-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 12px 16px;
    border-radius: 8px;
    font-size: 1rem;
    font-weight: 500;
    cursor: pointer;
    transition: all 0.2s;
    border: 1px solid var(--color-border);
  }

  .oauth-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .oauth-btn.google {
    background: white;
    color: #333;
  }

  .oauth-btn.google:hover:not(:disabled) {
    background: #f5f5f5;
  }

  .divider {
    display: flex;
    align-items: center;
    gap: 16px;
    margin: 8px 0;
  }

  .divider::before,
  .divider::after {
    content: '';
    flex: 1;
    height: 1px;
    background: var(--color-border);
  }

  .divider span {
    color: var(--color-text-muted);
    font-size: 0.85rem;
  }

  .email-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: 12px;
    padding: 12px 16px;
    background: var(--color-primary);
    color: white;
    border: none;
    border-radius: 8px;
    font-size: 1rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.2s;
  }

  .email-btn:hover:not(:disabled) {
    background: var(--color-primary-hover);
  }

  .email-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .terms {
    margin-top: 20px;
    text-align: center;
    font-size: 0.8rem;
    color: var(--color-text-muted);
  }

  .terms a {
    color: var(--color-primary);
    text-decoration: none;
  }

  .terms a:hover {
    text-decoration: underline;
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

  .loading-status {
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
