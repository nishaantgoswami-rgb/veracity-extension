/**
 * Authentication state management using GoTrue (self-hosted Supabase Auth).
 *
 * GoTrue is the auth engine used by Supabase.  We talk to it via @supabase/auth-js
 * which handles session storage, token refresh, and OAuth flows automatically.
 *
 * On web:  GoTrue is proxied through the API server at /auth/gotrue.
 * On desktop (Tauri): GoTrue URL is configured via VITE_GOTRUE_URL or falls back
 *   to the proxy. The Tauri transport does not use JWTs — auth state is only used
 *   for displaying the user's identity in the UI.
 */

import { writable, derived, get } from 'svelte/store';
import { GoTrueClient } from '@supabase/auth-js';
import type { User as GoTrueUser } from '@supabase/auth-js';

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
  isLoading: boolean;
  error: string | null;
}

// ============================================================================
// GoTrue client
// ============================================================================

/**
 * Resolve the GoTrue base URL.
 *
 * Priority:
 * 1. VITE_GOTRUE_URL env var (set at build time for production)
 * 2. Relative URL /auth/gotrue (proxied by the API server at runtime)
 *
 * The relative URL works on web because the API server proxies
 * /auth/gotrue/* to the actual GoTrue instance.
 */
function getGoTrueUrl(): string {
  if (typeof import.meta !== 'undefined') {
    const env = (import.meta as { env?: Record<string, unknown> }).env;
    if (env?.VITE_GOTRUE_URL && typeof env.VITE_GOTRUE_URL === 'string') {
      return env.VITE_GOTRUE_URL;
    }
  }
  // Resolve relative URL against current origin so GoTrue client gets a full URL
  if (typeof window !== 'undefined') {
    return `${window.location.origin}/auth/gotrue`;
  }
  return 'http://localhost:3000/auth/gotrue';
}

let goTrueClient: GoTrueClient | null = null;

function getGoTrue(): GoTrueClient {
  if (!goTrueClient) {
    goTrueClient = new GoTrueClient({
      url: getGoTrueUrl(),
      autoRefreshToken: true,
      persistSession: true,
      detectSessionInUrl: true,
      storageKey: 'veracity-auth',
    });

    // Mirror GoTrue auth state changes into our Svelte store
    goTrueClient.onAuthStateChange((_event, session) => {
      if (session) {
        const user = mapGoTrueUser(session.user);
        auth._set({ user, accessToken: session.access_token, isLoading: false, error: null });
      } else {
        auth._set({ user: null, accessToken: null, isLoading: false, error: null });
      }
    });
  }
  return goTrueClient;
}

// ============================================================================
// Helpers
// ============================================================================

function mapGoTrueUser(goTrueUser: GoTrueUser): User {
  const meta = goTrueUser.user_metadata ?? {};
  // Plan comes from app_metadata (set server-side) or defaults to free
  const appMeta = goTrueUser.app_metadata ?? {};
  const plan = (appMeta.plan as 'free' | 'standard' | 'premium') ?? 'free';

  return {
    id: goTrueUser.id,
    email: goTrueUser.email ?? '',
    name: (meta.full_name as string) ?? (meta.name as string) ?? (meta.preferred_username as string) ?? null,
    avatar_url: (meta.avatar_url as string) ?? (meta.picture as string) ?? null,
    plan,
  };
}

// ============================================================================
// Auth store
// ============================================================================

const initialState: AuthState = {
  user: null,
  accessToken: null,
  isLoading: true,
  error: null,
};

function createAuthStore() {
  const { subscribe, set, update } = writable<AuthState>(initialState);

  /**
   * Initialize auth from persisted session (call once on app start).
   */
  async function init(): Promise<void> {
    update(s => ({ ...s, isLoading: true, error: null }));
    try {
      const gt = getGoTrue();
      // getSession may return a stale token — force a refresh to validate
      const { data: { session: cached } } = await gt.getSession();
      if (cached) {
        // Attempt refresh to ensure the session is still valid
        const { data: { session: refreshed }, error: refreshError } = await gt.refreshSession();
        if (refreshed) {
          const user = mapGoTrueUser(refreshed.user);
          set({ user, accessToken: refreshed.access_token, isLoading: false, error: null });
        } else {
          // Refresh failed — session is dead
          console.warn('Session refresh failed on init:', refreshError?.message);
          await gt.signOut();
          set({ ...initialState, isLoading: false });
        }
      } else {
        set({ ...initialState, isLoading: false });
      }
    } catch (err) {
      console.error('Auth init failed:', err);
      set({ user: null, accessToken: null, isLoading: false, error: String(err) });
    }
  }

  /**
   * Handle the OAuth redirect callback (call on /auth/callback page).
   */
  async function handleCallback(): Promise<boolean> {
    update(s => ({ ...s, isLoading: true, error: null }));
    try {
      const gt = getGoTrue();
      const { data: { session }, error } = await gt.getSession();
      if (error) throw error;
      if (session) {
        const user = mapGoTrueUser(session.user);
        set({ user, accessToken: session.access_token, isLoading: false, error: null });
        return true;
      }
      set({ ...initialState, isLoading: false });
      return false;
    } catch (err) {
      console.error('Auth callback failed:', err);
      set({ user: null, accessToken: null, isLoading: false, error: String(err) });
      return false;
    }
  }

  function setUser(user: User, accessToken: string): void {
    set({ user, accessToken, isLoading: false, error: null });
  }

  function clearSession(): void {
    set({ user: null, accessToken: null, isLoading: false, error: null });
  }

  function setError(error: string): void {
    update(s => ({ ...s, error, isLoading: false }));
  }

  function setLoading(isLoading: boolean): void {
    update(s => ({ ...s, isLoading }));
  }

  /** Internal setter for auth state change listener. */
  function _set(state: AuthState): void {
    set(state);
  }

  return { subscribe, init, handleCallback, setUser, clearSession, setError, setLoading, _set };
}

export const auth = createAuthStore();

// ============================================================================
// Derived stores
// ============================================================================

export const isAuthenticated = derived(auth, $a => $a.user !== null);
export const user = derived(auth, $a => $a.user);
export const userPlan = derived(auth, $a => $a.user?.plan ?? 'free');
export const isLoading = derived(auth, $a => $a.isLoading);

// ============================================================================
// Auth actions
// ============================================================================

export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI__' in window;
}

/**
 * Start the login flow.
 *
 * Web: Redirects to GoTrue's OAuth provider selection or email login page.
 * Desktop: For now delegates to web flow (GoTrue popup/redirect).
 *   Full desktop loopback server support can be added later.
 */
export async function login(provider: 'google' | 'github' | 'email' = 'google'): Promise<void> {
  auth.setLoading(true);
  try {
    const gt = getGoTrue();
    const redirectTo = `${window.location.origin}/auth/callback`;

    if (provider === 'email') {
      // Email login is handled separately via signInWithPassword or signInWithOtp
      auth.setLoading(false);
      return;
    }

    const { error } = await gt.signInWithOAuth({
      provider,
      options: { redirectTo },
    });
    if (error) throw error;
  } catch (err) {
    console.error('Login failed:', err);
    auth.setError(err instanceof Error ? err.message : 'Failed to start login');
  }
}

export async function loginWithEmail(email: string, password: string): Promise<boolean> {
  auth.setLoading(true);
  try {
    const gt = getGoTrue();
    const { data, error } = await gt.signInWithPassword({ email, password });
    if (error) throw error;
    if (data.session) {
      const u = mapGoTrueUser(data.session.user);
      auth.setUser(u, data.session.access_token);
      return true;
    }
    auth.setLoading(false);
    return false;
  } catch (err) {
    console.error('Email login failed:', err);
    auth.setError(err instanceof Error ? err.message : 'Login failed');
    return false;
  }
}

export async function signupWithEmail(email: string, password: string): Promise<boolean> {
  auth.setLoading(true);
  try {
    const gt = getGoTrue();
    const { data, error } = await gt.signUp({ email, password });
    if (error) throw error;
    if (data.session) {
      const u = mapGoTrueUser(data.session.user);
      auth.setUser(u, data.session.access_token);
      return true;
    }
    // Auto-confirm is off: user needs to confirm email
    auth.setLoading(false);
    return false;
  } catch (err) {
    console.error('Sign up failed:', err);
    auth.setLoading(false);
    throw err; // re-throw so caller can distinguish error from "email confirmation required"
  }
}

export async function loginWithGoogle(): Promise<void> {
  return login('google');
}

export async function loginWithGithub(): Promise<void> {
  return login('github');
}

export async function logout(): Promise<void> {
  try {
    const gt = getGoTrue();
    await gt.signOut();
    auth.clearSession();
  } catch (err) {
    console.error('Logout failed:', err);
    auth.clearSession();
  }
}

export async function updateDisplayName(name: string): Promise<void> {
  const gt = getGoTrue();
  const { data, error } = await gt.updateUser({ data: { full_name: name } });
  if (error) throw error;
  if (data.user) {
    const mapped = mapGoTrueUser(data.user);
    auth._set({ ...get(auth), user: mapped });
  }
}

export function getAccessToken(): string | null {
  return get(auth).accessToken;
}

/**
 * Make an authenticated fetch.  Automatically refreshes a 401.
 */
export async function authFetch(url: string, options: RequestInit = {}): Promise<Response> {
  const token = getAccessToken();
  const headers = new Headers(options.headers);
  if (token) headers.set('Authorization', `Bearer ${token}`);

  const response = await fetch(url, { ...options, headers });

  if (response.status === 401 && token) {
    // Try to refresh session and retry once
    const gt = getGoTrue();
    const { data } = await gt.refreshSession();
    if (data.session) {
      auth.setUser(mapGoTrueUser(data.session.user), data.session.access_token);
      headers.set('Authorization', `Bearer ${data.session.access_token}`);
      return fetch(url, { ...options, headers });
    }
    auth.clearSession();
  }

  return response;
}

/**
 * Handle OAuth callback — call on the /auth/callback route.
 */
export async function handleOAuthCallback(): Promise<boolean> {
  return auth.handleCallback();
}

// Desktop deep-link listener kept for future desktop OAuth work.
// GoTrue supports desktop OAuth but requires additional setup with the
// custom URL scheme and token exchange.  For now desktop uses the Tauri
// transport and does not require a JWT.
export async function setupDeepLinkListener(): Promise<void> {
  // No-op for now — GoTrue session is handled via detectSessionInUrl
}

// Legacy exports
export { login as sendMagicLink };
export function getAuthProviders() {
  return Promise.resolve({ google: true, github: true, email: true });
}
