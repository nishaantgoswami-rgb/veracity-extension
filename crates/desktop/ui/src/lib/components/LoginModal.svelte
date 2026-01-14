<script lang="ts">
  import { onMount } from 'svelte';
  import {
    getAuthProviders,
    loginWithGoogle,
    loginWithGitHub,
    sendMagicLink,
    type AuthProviders,
  } from '../stores/auth';

  // Props
  let { onClose }: { onClose: () => void } = $props();

  // State
  let providers: AuthProviders | null = $state(null);
  let email = $state('');
  let emailSent = $state(false);
  let isLoading = $state(false);
  let error = $state<string | null>(null);

  onMount(async () => {
    try {
      providers = await getAuthProviders();
    } catch (err) {
      error = 'Failed to load login options';
    }
  });

  async function handleGoogleLogin() {
    isLoading = true;
    error = null;
    try {
      await loginWithGoogle();
      // OAuth flow opens in browser, modal stays open
      // User will be redirected back after auth
    } catch (err) {
      error = err instanceof Error ? err.message : 'Google login failed';
    } finally {
      isLoading = false;
    }
  }

  async function handleGitHubLogin() {
    isLoading = true;
    error = null;
    try {
      await loginWithGitHub();
    } catch (err) {
      error = err instanceof Error ? err.message : 'GitHub login failed';
    } finally {
      isLoading = false;
    }
  }

  async function handleEmailSubmit(e: Event) {
    e.preventDefault();
    if (!email.trim()) return;

    isLoading = true;
    error = null;
    try {
      await sendMagicLink(email);
      emailSent = true;
    } catch (err) {
      error = err instanceof Error ? err.message : 'Failed to send magic link';
    } finally {
      isLoading = false;
    }
  }

  function handleBackdropClick(e: MouseEvent) {
    if (e.target === e.currentTarget) {
      onClose();
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      onClose();
    }
  }
</script>

<svelte:window onkeydown={handleKeydown} />

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  class="modal-backdrop"
  onclick={handleBackdropClick}
  onkeydown={(e) => e.key === 'Escape' && onClose()}
  role="dialog"
  aria-modal="true"
  tabindex="-1"
>
  <div class="modal">
    <button class="close-btn" onclick={onClose} aria-label="Close">
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M18 6L6 18M6 6l12 12" />
      </svg>
    </button>

    <div class="modal-header">
      <h2>Sign in to Veracity</h2>
      <p class="subtitle">Sync your settings across devices and unlock premium features</p>
    </div>

    {#if error}
      <div class="error-message" role="alert">
        {error}
      </div>
    {/if}

    {#if emailSent}
      <div class="success-message">
        <svg width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
          <path d="M22 11.08V12a10 10 0 1 1-5.93-9.14" />
          <polyline points="22 4 12 14.01 9 11.01" />
        </svg>
        <div>
          <p><strong>Check your email!</strong></p>
          <p>We sent a magic link to <strong>{email}</strong></p>
        </div>
      </div>
    {:else}
      <div class="login-options">
        {#if providers?.google}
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
        {/if}

        {#if providers?.github}
          <button
            class="oauth-btn github"
            onclick={handleGitHubLogin}
            disabled={isLoading}
          >
            <svg width="20" height="20" viewBox="0 0 24 24" fill="currentColor">
              <path d="M12 0C5.374 0 0 5.373 0 12c0 5.302 3.438 9.8 8.207 11.387.599.111.793-.261.793-.577v-2.234c-3.338.726-4.033-1.416-4.033-1.416-.546-1.387-1.333-1.756-1.333-1.756-1.089-.745.083-.729.083-.729 1.205.084 1.839 1.237 1.839 1.237 1.07 1.834 2.807 1.304 3.492.997.107-.775.418-1.305.762-1.604-2.665-.305-5.467-1.334-5.467-5.931 0-1.311.469-2.381 1.236-3.221-.124-.303-.535-1.524.117-3.176 0 0 1.008-.322 3.301 1.23A11.509 11.509 0 0112 5.803c1.02.005 2.047.138 3.006.404 2.291-1.552 3.297-1.23 3.297-1.23.653 1.653.242 2.874.118 3.176.77.84 1.235 1.911 1.235 3.221 0 4.609-2.807 5.624-5.479 5.921.43.372.823 1.102.823 2.222v3.293c0 .319.192.694.801.576C20.566 21.797 24 17.3 24 12c0-6.627-5.373-12-12-12z"/>
            </svg>
            Continue with GitHub
          </button>
        {/if}

        {#if providers?.email}
          <div class="divider">
            <span>or</span>
          </div>

          <form onsubmit={handleEmailSubmit}>
            <input
              type="email"
              bind:value={email}
              placeholder="Enter your email"
              disabled={isLoading}
              required
            />
            <button type="submit" class="email-btn" disabled={isLoading || !email.trim()}>
              {#if isLoading}
                Sending...
              {:else}
                Send Magic Link
              {/if}
            </button>
          </form>
        {/if}
      </div>

      <p class="terms">
        By signing in, you agree to our <a href="https://veracity.life/terms" target="_blank">Terms of Service</a>
        and <a href="https://veracity.life/privacy" target="_blank">Privacy Policy</a>.
      </p>
    {/if}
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

  .success-message {
    display: flex;
    gap: 12px;
    align-items: flex-start;
    background: rgba(63, 185, 80, 0.1);
    border: 1px solid rgba(63, 185, 80, 0.3);
    color: #3fb950;
    padding: 16px;
    border-radius: 8px;
    margin-bottom: 16px;
  }

  .success-message p {
    margin: 0;
  }

  .success-message p:first-child {
    margin-bottom: 4px;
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

  .oauth-btn.github {
    background: #24292f;
    color: white;
    border-color: #24292f;
  }

  .oauth-btn.github:hover:not(:disabled) {
    background: #32383f;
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

  form {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  input[type="email"] {
    padding: 12px 16px;
    border: 1px solid var(--color-border);
    border-radius: 8px;
    background: var(--color-bg);
    color: var(--color-text);
    font-size: 1rem;
  }

  input[type="email"]:focus {
    outline: none;
    border-color: var(--color-primary);
  }

  .email-btn {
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
</style>
