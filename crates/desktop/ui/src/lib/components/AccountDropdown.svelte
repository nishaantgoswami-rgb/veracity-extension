<script lang="ts">
  import { user, userPlan, logout } from '../stores/auth';

  // Props
  let { onShowLogin, onShowSettings, collapsed = false }: { onShowLogin: () => void; onShowSettings: () => void; collapsed?: boolean } = $props();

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
      case 'premium': return 'var(--source-independent)';
      case 'standard': return 'var(--accent-primary)';
      default: return 'var(--text-muted)';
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

<div class="account-dropdown" class:collapsed>
  {#if $user}
    <button class="account-btn" onclick={toggleDropdown} aria-expanded={isOpen} title={collapsed ? $user.name || 'Account' : undefined}>
      {#if $user.avatar_url}
        <img src={$user.avatar_url} alt="" class="avatar" />
      {:else}
        <div class="avatar-placeholder">
          {$user.name?.[0] || $user.email?.[0]?.toUpperCase() || '?'}
        </div>
      {/if}
      {#if !collapsed}
        <span class="plan-badge" style="background-color: {getPlanColor($userPlan)}">
          {$userPlan}
        </span>
      {/if}
    </button>

    {#if isOpen}
      <div class="dropdown-menu">
        <div class="user-info">
          <div class="user-name">{$user.name || 'Veracity User'}</div>
          <div class="user-email">{$user.email}</div>
        </div>

        <div class="menu-divider"></div>

        <button class="menu-item" onclick={() => { closeDropdown(); onShowSettings(); }}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
          Settings
        </button>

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
    <button class="sign-in-btn" onclick={toggleDropdown} aria-expanded={isOpen} title={collapsed ? 'Sign In' : undefined}>
      <svg width="14" height="14" viewBox="0 0 16 16" fill="currentColor">
        <path d="M8 8a3 3 0 1 0 0-6 3 3 0 0 0 0 6zm2-3a2 2 0 1 1-4 0 2 2 0 0 1 4 0zm4 8c0 1-1 1-1 1H3s-1 0-1-1 1-4 6-4 6 3 6 4zm-1-.004c-.001-.246-.154-.986-.832-1.664C11.516 10.68 10.289 10 8 10c-2.29 0-3.516.68-4.168 1.332-.678.678-.83 1.418-.832 1.664h10z"/>
      </svg>
      {#if !collapsed}
        Sign In
        <svg class="dropdown-arrow" width="10" height="10" viewBox="0 0 16 16" fill="currentColor">
          <path d="M4 6l4 4 4-4"/>
        </svg>
      {/if}
    </button>

    {#if isOpen}
      <div class="dropdown-menu">
        <button class="menu-item" onclick={() => { closeDropdown(); onShowLogin(); }}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <path d="M15 3h4a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2h-4" />
            <polyline points="10 17 15 12 10 7" />
            <line x1="15" y1="12" x2="3" y2="12" />
          </svg>
          Sign In
        </button>
        
        <div class="menu-divider"></div>
        
        <button class="menu-item" onclick={() => { closeDropdown(); onShowSettings(); }}>
          <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2">
            <circle cx="12" cy="12" r="3" />
            <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 0 1 0 2.83 2 2 0 0 1-2.83 0l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-2 2 2 2 0 0 1-2-2v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 0 1-2.83 0 2 2 0 0 1 0-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1-2-2 2 2 0 0 1 2-2h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 0 1 0-2.83 2 2 0 0 1 2.83 0l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 2-2 2 2 0 0 1 2 2v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 0 1 2.83 0 2 2 0 0 1 0 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 2 2 2 2 0 0 1-2 2h-.09a1.65 1.65 0 0 0-1.51 1z" />
          </svg>
          Settings
        </button>
      </div>
    {/if}
  {/if}
</div>

<style>
  .account-dropdown {
    position: relative;
  }

  .account-btn {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    background: transparent;
    border: none;
    cursor: pointer;
    padding: 6px var(--spacing-sm);
    border-radius: var(--border-radius);
    transition: all 0.2s ease;
    color: var(--text-secondary);
  }

  .account-btn:hover {
    background: var(--bg-hover);
    color: var(--text-primary);
  }

  .avatar {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    object-fit: cover;
    border: 1px solid var(--glass-border-light);
  }

  .avatar-placeholder {
    width: 28px;
    height: 28px;
    border-radius: 50%;
    background: var(--glass-bg-light);
    border: 1px solid var(--glass-border-glow);
    color: var(--accent-primary);
    display: flex;
    align-items: center;
    justify-content: center;
    font-weight: 600;
    font-size: var(--font-size-xs);
  }

  .plan-badge {
    font-size: var(--font-size-xs);
    text-transform: uppercase;
    padding: 2px 6px;
    border-radius: 4px;
    color: white;
    font-weight: 600;
    letter-spacing: 0.5px;
    opacity: 0.9;
  }

  .sign-in-btn {
    display: flex;
    align-items: center;
    gap: var(--spacing-sm);
    padding: 6px var(--spacing-md);
    background: transparent;
    color: var(--text-secondary);
    border: none;
    border-radius: var(--border-radius);
    font-size: var(--font-size-sm);
    font-weight: 500;
    cursor: pointer;
    transition: all 0.2s ease;
  }

  .sign-in-btn:hover {
    background: var(--glass-bg-light);
    color: var(--text-primary);
  }

  .dropdown-arrow {
    opacity: 0.5;
    margin-left: 2px;
  }

  .sign-in-btn svg:first-child {
    opacity: 0.7;
  }

  .sign-in-btn:hover svg:first-child {
    opacity: 1;
  }

  .dropdown-menu {
    position: absolute;
    top: calc(100% + var(--spacing-sm));
    left: 0;
    background: var(--bg-primary);
    border: 1px solid var(--border-color);
    border-radius: var(--border-radius);
    box-shadow: var(--shadow-md);
    min-width: 220px;
    z-index: 100;
    overflow: hidden;
  }

  .user-info {
    padding: var(--spacing-md);
  }

  .user-name {
    font-weight: 600;
    color: var(--text-primary);
    font-size: var(--font-size-sm);
  }

  .user-email {
    font-size: var(--font-size-xs);
    color: var(--text-secondary);
    margin-top: 2px;
  }

  .menu-divider {
    height: 1px;
    background: var(--border-color);
  }

  .menu-item {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 10px var(--spacing-md);
    color: var(--text-secondary);
    text-decoration: none;
    font-size: var(--font-size-sm);
    cursor: pointer;
    transition: all 0.15s ease;
    border: none;
    background: none;
    width: 100%;
    text-align: left;
  }

  .menu-item:hover {
    background: var(--glass-bg-light);
    color: var(--text-primary);
  }

  .menu-item svg {
    opacity: 0.7;
    flex-shrink: 0;
  }

  .menu-item:hover svg {
    opacity: 1;
  }

  /* Collapsed state */
  .account-dropdown.collapsed .sign-in-btn {
    padding: 6px;
    justify-content: center;
  }

  .account-dropdown.collapsed .account-btn {
    padding: var(--spacing-xs);
  }
</style>
