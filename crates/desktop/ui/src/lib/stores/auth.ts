/**
 * Authentication state management.
 * Handles user session, tokens, and subscription status.
 */

import { writable, derived, get } from 'svelte/store';

// ============================================================================
// Types
// ============================================================================

export interface User {
  id: string;
  email: string;
  name: string | null;
  avatar_url: string | null;
  plan: 'free' | 'standard' | 'premium';
}

export interface AuthState {
  user: User | null;
  accessToken: string | null;
  refreshToken: string | null;
  isLoading: boolean;
  error: string | null;
}

export interface AuthResponse {
  access_token: string;
  token_type: string;
  expires_in: number;
  refresh_token: string;
  user: User;
}

export interface AuthProviders {
  google: boolean;
  github: boolean;
  email: boolean;
}

// ============================================================================
// Constants
// ============================================================================

const API_BASE_URL = import.meta.env.VITE_API_URL || 'https://api.veracity.life';
const TOKEN_STORAGE_KEY = 'veracity_auth';

// ============================================================================
// Store
// ============================================================================

function createAuthStore() {
  const initialState: AuthState = {
    user: null,
    accessToken: null,
    refreshToken: null,
    isLoading: true,
    error: null,
  };

  const { subscribe, set, update } = writable<AuthState>(initialState);

  // Load saved session on init
  async function init() {
    update(s => ({ ...s, isLoading: true }));
    
    try {
      const saved = localStorage.getItem(TOKEN_STORAGE_KEY);
      if (saved) {
        const { refreshToken } = JSON.parse(saved);
        
        // Try to refresh the token to validate session
        if (refreshToken) {
          const response = await fetch(`${API_BASE_URL}/auth/refresh`, {
            method: 'POST',
            headers: { 'Content-Type': 'application/json' },
            body: JSON.stringify({ refresh_token: refreshToken }),
          });

          if (response.ok) {
            const data: AuthResponse = await response.json();
            setSession(data);
            return;
          }
        }
        
        // If refresh failed, clear session
        clearSession();
      }
    } catch (err) {
      console.error('Failed to restore auth session:', err);
      clearSession();
    } finally {
      update(s => ({ ...s, isLoading: false }));
    }
  }

  function setSession(data: AuthResponse) {
    const state: AuthState = {
      user: data.user,
      accessToken: data.access_token,
      refreshToken: data.refresh_token,
      isLoading: false,
      error: null,
    };

    // Persist to storage
    localStorage.setItem(TOKEN_STORAGE_KEY, JSON.stringify({
      accessToken: data.access_token,
      refreshToken: data.refresh_token,
      user: data.user,
    }));

    set(state);
  }

  function clearSession() {
    localStorage.removeItem(TOKEN_STORAGE_KEY);
    set({
      user: null,
      accessToken: null,
      refreshToken: null,
      isLoading: false,
      error: null,
    });
  }

  function setError(error: string) {
    update(s => ({ ...s, error, isLoading: false }));
  }

  function setLoading(isLoading: boolean) {
    update(s => ({ ...s, isLoading }));
  }

  return {
    subscribe,
    init,
    setSession,
    clearSession,
    setError,
    setLoading,
  };
}

export const auth = createAuthStore();

// ============================================================================
// Derived Stores
// ============================================================================

export const isAuthenticated = derived(auth, $auth => $auth.user !== null);
export const user = derived(auth, $auth => $auth.user);
export const userPlan = derived(auth, $auth => $auth.user?.plan ?? 'free');
export const isLoading = derived(auth, $auth => $auth.isLoading);

// ============================================================================
// API Functions
// ============================================================================

/**
 * Get available auth providers.
 */
export async function getAuthProviders(): Promise<AuthProviders> {
  const response = await fetch(`${API_BASE_URL}/auth/providers`);
  if (!response.ok) {
    throw new Error('Failed to get auth providers');
  }
  return response.json();
}

/**
 * Initiate Google OAuth login.
 * Opens browser to Google auth page.
 */
export async function loginWithGoogle(): Promise<void> {
  auth.setLoading(true);
  try {
    const response = await fetch(`${API_BASE_URL}/auth/google`);
    if (!response.ok) {
      throw new Error('Failed to initiate Google login');
    }
    const { url } = await response.json();
    
    // Open OAuth URL - on desktop this opens system browser
    window.open(url, '_blank');
    
    // Note: The callback will be handled by the API server,
    // which redirects to the frontend with tokens
  } catch (err) {
    auth.setError(err instanceof Error ? err.message : 'Login failed');
    throw err;
  } finally {
    auth.setLoading(false);
  }
}

/**
 * Initiate GitHub OAuth login.
 */
export async function loginWithGitHub(): Promise<void> {
  auth.setLoading(true);
  try {
    const response = await fetch(`${API_BASE_URL}/auth/github`);
    if (!response.ok) {
      throw new Error('Failed to initiate GitHub login');
    }
    const { url } = await response.json();
    window.open(url, '_blank');
  } catch (err) {
    auth.setError(err instanceof Error ? err.message : 'Login failed');
    throw err;
  } finally {
    auth.setLoading(false);
  }
}

/**
 * Request magic link email.
 */
export async function sendMagicLink(email: string): Promise<void> {
  auth.setLoading(true);
  try {
    const response = await fetch(`${API_BASE_URL}/auth/magic-link`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email }),
    });
    if (!response.ok) {
      throw new Error('Failed to send magic link');
    }
  } catch (err) {
    auth.setError(err instanceof Error ? err.message : 'Failed to send magic link');
    throw err;
  } finally {
    auth.setLoading(false);
  }
}

/**
 * Handle OAuth callback with tokens.
 * Called when redirected back from OAuth provider.
 */
export async function handleOAuthCallback(params: URLSearchParams): Promise<void> {
  const accessToken = params.get('access_token');
  const refreshToken = params.get('refresh_token');
  
  if (!accessToken || !refreshToken) {
    const error = params.get('error') || 'Missing tokens in callback';
    auth.setError(error);
    return;
  }

  // Fetch user info with the token
  try {
    const response = await fetch(`${API_BASE_URL}/users/me`, {
      headers: { 'Authorization': `Bearer ${accessToken}` },
    });
    
    if (!response.ok) {
      throw new Error('Failed to get user info');
    }
    
    const user = await response.json();
    auth.setSession({
      access_token: accessToken,
      token_type: 'Bearer',
      expires_in: 604800, // 7 days
      refresh_token: refreshToken,
      user,
    });
  } catch (err) {
    auth.setError(err instanceof Error ? err.message : 'Authentication failed');
  }
}

/**
 * Refresh the access token.
 */
export async function refreshAccessToken(): Promise<boolean> {
  const state = get(auth);
  if (!state.refreshToken) {
    return false;
  }

  try {
    const response = await fetch(`${API_BASE_URL}/auth/refresh`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ refresh_token: state.refreshToken }),
    });

    if (!response.ok) {
      auth.clearSession();
      return false;
    }

    const data: AuthResponse = await response.json();
    auth.setSession(data);
    return true;
  } catch (err) {
    console.error('Token refresh failed:', err);
    auth.clearSession();
    return false;
  }
}

/**
 * Logout the current user.
 */
export async function logout(): Promise<void> {
  const state = get(auth);
  
  try {
    if (state.accessToken) {
      await fetch(`${API_BASE_URL}/auth/logout`, {
        method: 'POST',
        headers: { 'Authorization': `Bearer ${state.accessToken}` },
      });
    }
  } catch (err) {
    console.error('Logout request failed:', err);
  }
  
  auth.clearSession();
}

/**
 * Make authenticated API request.
 */
export async function authFetch(
  path: string,
  options: RequestInit = {}
): Promise<Response> {
  const state = get(auth);
  
  const headers = new Headers(options.headers);
  if (state.accessToken) {
    headers.set('Authorization', `Bearer ${state.accessToken}`);
  }

  let response = await fetch(`${API_BASE_URL}${path}`, {
    ...options,
    headers,
  });

  // If 401, try to refresh and retry
  if (response.status === 401 && state.refreshToken) {
    const refreshed = await refreshAccessToken();
    if (refreshed) {
      const newState = get(auth);
      headers.set('Authorization', `Bearer ${newState.accessToken}`);
      response = await fetch(`${API_BASE_URL}${path}`, {
        ...options,
        headers,
      });
    }
  }

  return response;
}
