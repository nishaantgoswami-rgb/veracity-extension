<script lang="ts">
  import { loginWithGoogle, loginWithEmail, signupWithEmail, isAuthenticated } from '../stores/auth';
  import { trapFocus } from '../utils/focusTrap';

  // Props
  let { onClose }: { onClose: () => void } = $props();

  // State
  let isLoading = $state(false);
  let error = $state<string | null>(null);
  let emailMode = $state(false);
  let mode = $state<'signin' | 'signup'>('signin');
  let email = $state('');
  let password = $state('');
  let confirmMessage = $state<string | null>(null);
  let modalPanelEl: HTMLElement;
  let previouslyFocused: HTMLElement | null = null;

  // Close modal when authentication succeeds
  $effect(() => {
    if ($isAuthenticated) {
      onClose();
    }
  });

  // Focus trap
  $effect(() => {
    if (modalPanelEl) {
      previouslyFocused = document.activeElement as HTMLElement;
      const cleanup = trapFocus(modalPanelEl);
      return () => {
        cleanup();
        previouslyFocused?.focus();
      };
    }
  });

  async function handleGoogleLogin() {
    isLoading = true;
    error = null;
    try {
      await loginWithGoogle();
    } catch (err) {
      error = err instanceof Error ? err.message : 'Login failed';
      isLoading = false;
    }
  }

  async function handleEmailSubmit(e: SubmitEvent) {
    e.preventDefault();
    if (!email || !password) return;
    isLoading = true;
    error = null;
    confirmMessage = null;
    try {
      if (mode === 'signin') {
        const ok = await loginWithEmail(email, password);
        if (!ok) {
          error = 'Invalid email or password.';
        }
      } else {
        const ok = await signupWithEmail(email, password);
        if (!ok) {
          // Auto-confirm off — email confirmation required
          confirmMessage = 'Account created! Check your email to confirm your address before signing in.';
          emailMode = false;
        }
      }
    } catch (err) {
      error = err instanceof Error ? err.message : 'Authentication failed';
    } finally {
      isLoading = false;
    }
  }

  function handleBackdropClick(e: MouseEvent) {
    if (e.target === e.currentTarget) onClose();
  }

  function handleBackdropKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' || e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onClose();
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') onClose();
  }

  function showEmailForm() {
    emailMode = true;
    error = null;
    confirmMessage = null;
  }

  function backToOptions() {
    emailMode = false;
    error = null;
  }
</script>

<div class="modal-overlay" role="button" tabindex="0" aria-label="Close sign in modal" onclick={handleBackdropClick} onkeydown={handleBackdropKeydown}>
  <div
    class="modal"
    role="dialog"
    aria-modal="true"
    aria-labelledby="login-modal-title"
    tabindex="-1"
    bind:this={modalPanelEl}
    onkeydown={handleKeydown}
  >
    <button class="close-btn" onclick={onClose} aria-label="Close">
      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
        <path d="M18 6L6 18M6 6l12 12" />
      </svg>
    </button>

    <div class="modal-header">
      <h2 id="login-modal-title">
        {#if emailMode}
          {mode === 'signin' ? 'Sign in' : 'Create account'}
        {:else}
          Sign in to Veracity
        {/if}
      </h2>
      {#if !emailMode}
        <p class="subtitle">Sign in to save your research history and get the most out of Veracity.</p>
      {/if}
    </div>

    {#if error}
      <div class="error-message" role="alert" aria-live="polite">{error}</div>
    {/if}

    {#if confirmMessage}
      <div class="confirm-message" role="status" aria-live="polite">{confirmMessage}</div>
    {/if}

    {#if emailMode}
      <!-- Email / Password form -->
      <form class="email-form" onsubmit={handleEmailSubmit}>
        <label class="field-label" for="email-input">Email</label>
        <input
          id="email-input"
          class="field-input"
          type="email"
          placeholder="you@example.com"
          bind:value={email}
          autocomplete="email"
          required
          disabled={isLoading}
        />

        <label class="field-label" for="password-input">Password</label>
        <input
          id="password-input"
          class="field-input"
          type="password"
          placeholder={mode === 'signup' ? 'At least 8 characters' : 'Your password'}
          bind:value={password}
          autocomplete={mode === 'signin' ? 'current-password' : 'new-password'}
          minlength={mode === 'signup' ? 8 : undefined}
          required
          disabled={isLoading}
        />

        <button class="submit-btn" type="submit" disabled={isLoading || !email || !password}>
          {#if isLoading}
            {mode === 'signin' ? 'Signing in…' : 'Creating account…'}
          {:else}
            {mode === 'signin' ? 'Sign in' : 'Create account'}
          {/if}
        </button>
      </form>

      <div class="form-footer">
        {#if mode === 'signin'}
          <p>Don't have an account?
            <button class="link-btn" onclick={() => { mode = 'signup'; error = null; }}>Sign up</button>
          </p>
        {:else}
          <p>Already have an account?
            <button class="link-btn" onclick={() => { mode = 'signin'; error = null; }}>Sign in</button>
          </p>
        {/if}
        <button class="link-btn back-btn" onclick={backToOptions}>← Other options</button>
      </div>
    {:else}
      <!-- OAuth + Email button options -->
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

        <div class="divider"><span>or</span></div>

        <button class="email-btn" onclick={showEmailForm} disabled={isLoading}>
          <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <rect x="2" y="4" width="20" height="16" rx="2" />
            <path d="M22 6L12 13L2 6" />
          </svg>
          Continue with Email
        </button>
      </div>

      <p class="terms">
        By signing in, you agree to our <a href="https://veracity.life/terms" target="_blank">Terms of Service</a>
        and <a href="https://veracity.life/privacy" target="_blank">Privacy Policy</a>.
      </p>
    {/if}
  </div>
</div>

<style>
  .modal {
    max-width: 400px;
    padding: var(--spacing-xl);
  }

  .close-btn {
    position: absolute;
    top: var(--spacing-md);
    right: var(--spacing-md);
  }

  .modal-header {
    text-align: center;
    margin-bottom: var(--spacing-lg);
  }

  .modal-header h2 {
    margin: 0 0 var(--spacing-sm) 0;
    font-size: var(--font-size-xl);
    color: var(--text-primary);
  }

  .subtitle {
    color: var(--text-muted);
    font-size: var(--font-size-sm);
    margin: 0;
  }

  .error-message {
    background: var(--alert-danger-bg);
    border: 1px solid color-mix(in srgb, var(--accent-danger) 30%, transparent);
    color: var(--accent-danger);
    padding: var(--spacing-md);
    border-radius: var(--border-radius);
    margin-bottom: var(--spacing-md);
    font-size: var(--font-size-sm);
  }

  .confirm-message {
    background: color-mix(in srgb, var(--accent-success) 10%, transparent);
    border: 1px solid color-mix(in srgb, var(--accent-success) 30%, transparent);
    color: var(--accent-success);
    padding: var(--spacing-md);
    border-radius: var(--border-radius);
    margin-bottom: var(--spacing-md);
    font-size: var(--font-size-sm);
  }

  /* OAuth options */
  .login-options {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-md);
  }

  .oauth-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--spacing-md);
    padding: var(--spacing-md) var(--spacing-lg);
    border-radius: var(--border-radius);
    font-size: var(--font-size-md);
    font-weight: 500;
    cursor: pointer;
    transition: all 0.2s;
    border: 1px solid var(--border-color);
  }

  .oauth-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .oauth-btn.google {
    background: var(--text-primary);
    color: var(--bg-primary);
  }

  .oauth-btn.google:hover:not(:disabled) {
    background: var(--text-secondary);
  }

  .divider {
    display: flex;
    align-items: center;
    gap: var(--spacing-lg);
    margin: var(--spacing-sm) 0;
  }

  .divider::before,
  .divider::after {
    content: '';
    flex: 1;
    height: 1px;
    background: var(--border-color);
  }

  .divider span {
    color: var(--text-muted);
    font-size: var(--font-size-xs);
  }

  .email-btn {
    display: flex;
    align-items: center;
    justify-content: center;
    gap: var(--spacing-md);
    padding: var(--spacing-md) var(--spacing-lg);
    background: var(--accent-primary);
    color: var(--bg-primary);
    border: none;
    border-radius: var(--border-radius);
    font-size: var(--font-size-md);
    font-weight: 500;
    cursor: pointer;
    transition: background 0.2s;
  }

  .email-btn:hover:not(:disabled) {
    background: var(--accent-primary-hover);
  }

  .email-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  /* Email form */
  .email-form {
    display: flex;
    flex-direction: column;
    gap: var(--spacing-sm);
  }

  .field-label {
    font-size: var(--font-size-sm);
    color: var(--text-secondary);
    margin-bottom: 2px;
  }

  .field-input {
    width: 100%;
    padding: var(--spacing-sm) var(--spacing-md);
    background: var(--bg-secondary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    color: var(--text-primary);
    font-size: var(--font-size-md);
    box-sizing: border-box;
    outline: none;
    transition: border-color 0.15s;
  }

  .field-input:focus {
    border-color: var(--accent-primary);
  }

  .field-input:disabled {
    opacity: 0.6;
  }

  .submit-btn {
    margin-top: var(--spacing-sm);
    padding: var(--spacing-md) var(--spacing-lg);
    background: var(--accent-primary);
    color: var(--bg-primary);
    border: none;
    border-radius: var(--border-radius);
    font-size: var(--font-size-md);
    font-weight: 600;
    cursor: pointer;
    transition: background 0.2s;
  }

  .submit-btn:hover:not(:disabled) {
    background: var(--accent-primary-hover);
  }

  .submit-btn:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .form-footer {
    margin-top: var(--spacing-md);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: var(--spacing-sm);
    font-size: var(--font-size-sm);
    color: var(--text-muted);
  }

  .form-footer p {
    margin: 0;
  }

  .link-btn {
    background: none;
    border: none;
    color: var(--accent-primary);
    cursor: pointer;
    font-size: inherit;
    padding: 0;
    text-decoration: underline;
  }

  .link-btn:hover {
    color: var(--accent-primary-hover);
  }

  .back-btn {
    color: var(--text-muted);
    text-decoration: none;
    font-size: var(--font-size-xs);
  }

  .back-btn:hover {
    color: var(--text-secondary);
  }

  /* Terms */
  .terms {
    margin-top: var(--spacing-xl);
    text-align: center;
    font-size: var(--font-size-xs);
    color: var(--text-muted);
  }

  .terms a {
    color: var(--accent-primary);
    text-decoration: none;
  }

  .terms a:hover {
    text-decoration: underline;
  }
</style>
