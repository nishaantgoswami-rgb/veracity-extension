<script lang="ts">
  import { user, userPlan, logout } from '../stores/auth';

  // Props
  let { onShowLogin }: { onShowLogin: () => void } = $props();

  // State
  let isOpen = $state(false);

  function toggleDropdown() {
    isOpen = !isOpen;
  }

  function closeDropdown() {
    isOpen = false;
  }

  async function handleLogout() {
    closeDropdown();
    await logout();
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape' && isOpen) {
      closeDropdown();
    }
  }

  function handleClickOutside(e: MouseEvent) {
    const target = e.target as HTMLElement;
    if (!target.closest('.account-dropdown')) {
      closeDropdown();
    }
  }

  // Get plan badge color
  function getPlanColor(plan: string): string {
    switch (plan) {
      case 'premium': return '#a855f7';
      case 'standard': return '#3b82f6';
      default: return '#6b7280';
    }
  }

  $effect(() => {
    if (isOpen) {
      document.addEventListener('click', handleClickOutside);
      return () => document.removeEventListener('click', handleClickOutside);
    }
  });
</script>

<svelte:window onkeydown={handleKeydown} />

<div class="account-dropdown">
  {#if $user}
    <button class="account-btn" onclick={toggleDropdown} aria-expanded={isOpen}>
      {#if $user.avatar_url}
        <img src={$user.avatar_url} alt="" class="avatar" />
      {:else}
        <div class="avatar-placeholder">
          {$user.name?.[0] || $user.email[0].toUpperCase()}
        </div>
      {/if}
      <span class="plan-badge" style="background-color: {getPlanColor($userPlan)}">
        {$userPlan}
      </span>
    </button>

    {#if isOpen}
      <div class="dropdown-menu">
        <div class="user-info">
          <div class="user-name">{$user.name || 'Veracity User'}</div>
          <div class="user-email">{$user.email}</div>
        </div>

        <div class="menu-divider"></div>

        <a href="https://veracity.life/account" target="_blank" class="menu-item">
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M20 21v-2a4 4 0 0 0-4-4H8a4 4 0 0 0-4 4v2" />
            <circle cx="12" cy="7" r="4" />
          </svg>
          Account Settings
        </a>

        {#if $userPlan === 'free'}
          <a href="https://veracity.life/pricing" target="_blank" class="menu-item upgrade">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <path d="M12 2L2 7l10 5 10-5-10-5z" />
              <path d="M2 17l10 5 10-5" />
              <path d="M2 12l10 5 10-5" />
            </svg>
            Upgrade to Pro
          </a>
        {:else}
          <a href="https://veracity.life/account/billing" target="_blank" class="menu-item">
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
              <rect x="1" y="4" width="22" height="16" rx="2" ry="2" />
              <line x1="1" y1="10" x2="23" y2="10" />
            </svg>
            Billing
          </a>
        {/if}

        <div class="menu-divider"></div>

        <button class="menu-item" onclick={handleLogout}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4" />
            <polyline points="16 17 21 12 16 7" />
            <line x1="21" y1="12" x2="9" y2="12" />
          </svg>
          Sign Out
        </button>
      </div>
    {/if}
  {:else}
    <button class="sign-in-btn" onclick={onShowLogin}>
      Sign In
    </button>
  {/if}
</div>

<style>
  .account-dropdown {
    position: relative;
  }

  .account-btn {
    display: flex;
    align-items: center;
    gap: 8px;
    background: none;
    border: none;
    cursor: pointer;
    padding: 4px;
    border-radius: 8px;
    transition: background 0.2s;
  }

  .account-btn:hover {
    background: var(--color-surface-hover);
  }

  .avatar {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    object-fit: cover;
  }

  .avatar-placeholder {
    width: 32px;
    height: 32px;
    border-radius: 50%;
    background: var(--color-primary);
    color: white;
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 600;
    font-size: 0.9rem;
  }

  .plan-badge {
    font-size: 0.65rem;
    text-transform: uppercase;
    padding: 2px 6px;
    border-radius: 4px;
    color: white;
    font-weight: 600;
    letter-spacing: 0.5px;
  }

  .sign-in-btn {
    padding: 8px 16px;
    background: var(--color-primary);
    color: white;
    border: none;
    border-radius: 6px;
    font-size: 0.9rem;
    font-weight: 500;
    cursor: pointer;
    transition: background 0.2s;
  }

  .sign-in-btn:hover {
    background: var(--color-primary-hover);
  }

  .dropdown-menu {
    position: absolute;
    top: calc(100% + 8px);
    right: 0;
    background: var(--color-surface);
    border: 1px solid var(--color-border);
    border-radius: 8px;
    box-shadow: 0 8px 24px rgba(0, 0, 0, 0.3);
    min-width: 220px;
    z-index: 100;
    overflow: hidden;
  }

  .user-info {
    padding: 12px 16px;
  }

  .user-name {
    font-weight: 600;
    color: var(--color-text);
  }

  .user-email {
    font-size: 0.85rem;
    color: var(--color-text-muted);
    margin-top: 2px;
  }

  .menu-divider {
    height: 1px;
    background: var(--color-border);
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px 16px;
    color: var(--color-text);
    text-decoration: none;
    font-size: 0.9rem;
    cursor: pointer;
    transition: background 0.2s;
    border: none;
    background: none;
    width: 100%;
    text-align: left;
  }

  .menu-item:hover {
    background: var(--color-surface-hover);
  }

  .menu-item.upgrade {
    color: var(--color-primary);
  }

  .menu-item svg {
    opacity: 0.7;
  }
</style>
