/**
 * Authentication state management using Zitadel OIDC.
 * Handles user session, tokens, and subscription status.
 */

import { writable, derived, get } from 'svelte/store';
import { UserManager, WebStorageStateStore, User as OidcUser } from 'oidc-client-ts';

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
// OIDC Configuration
// ============================================================================

const ZITADEL_ISSUER = 'https://veracity-gxax5i.us1.zitadel.cloud';
const CLIENT_ID = '356005289855619184';

// Hardcode redirect URIs for now to debug the issue
// In dev mode, Tauri serves from http://localhost:1420
const REDIRECT_URI = 'http://localhost:1420/auth/callback';
const POST_LOGOUT_URI = 'http://localhost:1420';

// Log on module load
if (typeof window !== 'undefined') {
  console.log('=== AUTH DEBUG ===');
  console.log('window.location.origin:', window.location.origin);
  console.log('window.location.href:', window.location.href);
  console.log('REDIRECT_URI:', REDIRECT_URI);
  console.log('CLIENT_ID:', CLIENT_ID);
  console.log('==================');
}

// Create UserManager instance
let userManager: UserManager | null = null;

function getUserManager(): UserManager {
  if (!userManager) {
    userManager = new UserManager({
      authority: ZITADEL_ISSUER,
      client_id: CLIENT_ID,
      redirect_uri: REDIRECT_URI,
      post_logout_redirect_uri: POST_LOGOUT_URI,
      response_type: 'code',
      scope: 'openid profile email offline_access',
      userStore: new WebStorageStateStore({ store: localStorage }),
      automaticSilentRenew: true,
      // PKCE is enabled by default in oidc-client-ts
    });

    // Listen for token expiring
    userManager.events.addAccessTokenExpiring(() => {
      console.log('Access token expiring, will refresh automatically');
    });

    // Listen for user loaded (after silent renew)
    userManager.events.addUserLoaded((oidcUser) => {
      console.log('User loaded/refreshed');
      const user = mapOidcUser(oidcUser);
      auth.setUser(user, oidcUser.access_token);
    });

    // Listen for silent renew error
    userManager.events.addSilentRenewError((error) => {
      console.error('Silent renew error:', error);
      auth.setError('Session expired. Please log in again.');
    });

    // Listen for user signed out
    userManager.events.addUserSignedOut(() => {
      console.log('User signed out');
      auth.clearSession();
    });
  }
  return userManager;
}

// ============================================================================
// Helper Functions
// ============================================================================

/**
 * Map OIDC user claims to our User type.
 */
function mapOidcUser(oidcUser: OidcUser): User {
  const profile = oidcUser.profile;
  return {
    id: profile.sub,
    email: profile.email || '',
    name: profile.name || profile.preferred_username || null,
    avatar_url: profile.picture || null,
    // Default to free plan - can be updated from your backend
    plan: 'free',
  };
}

// ============================================================================
// Store
// ============================================================================

function createAuthStore() {
  const initialState: AuthState = {
    user: null,
    accessToken: null,
    isLoading: true,
    error: null,
  };

  const { subscribe, set, update } = writable<AuthState>(initialState);

  /**
   * Initialize auth state from stored session.
   */
  async function init() {
    update(s => ({ ...s, isLoading: true, error: null }));
    
    try {
      const um = getUserManager();
      
      // Check if we're handling a callback
      if (window.location.pathname === '/auth/callback') {
        // Will be handled by handleCallback
        update(s => ({ ...s, isLoading: false }));
        return;
      }

      // Try to get existing user from storage
      const oidcUser = await um.getUser();
      
      if (oidcUser && !oidcUser.expired) {
        const user = mapOidcUser(oidcUser);
        set({
          user,
          accessToken: oidcUser.access_token,
          isLoading: false,
          error: null,
        });
        console.log('Restored session for:', user.email);
      } else if (oidcUser && oidcUser.expired) {
        // Try silent renew
        try {
          const renewedUser = await um.signinSilent();
          if (renewedUser) {
            const user = mapOidcUser(renewedUser);
            set({
              user,
              accessToken: renewedUser.access_token,
              isLoading: false,
              error: null,
            });
            console.log('Renewed session for:', user.email);
          }
        } catch (err) {
          console.log('Silent renew failed, user needs to log in');
          await um.removeUser();
          set({ ...initialState, isLoading: false });
        }
      } else {
        set({ ...initialState, isLoading: false });
      }
    } catch (err) {
      console.error('Failed to initialize auth:', err);
      set({
        user: null,
        accessToken: null,
        isLoading: false,
        error: err instanceof Error ? err.message : 'Failed to initialize auth',
      });
    }
  }

  /**
   * Handle OIDC callback after login.
   */
  async function handleCallback(): Promise<boolean> {
    update(s => ({ ...s, isLoading: true, error: null }));
    
    try {
      const um = getUserManager();
      const oidcUser = await um.signinRedirectCallback();
      
      if (oidcUser) {
        const user = mapOidcUser(oidcUser);
        set({
          user,
          accessToken: oidcUser.access_token,
          isLoading: false,
          error: null,
        });
        console.log('Login successful for:', user.email);
        return true;
      }
      
      set({ ...initialState, isLoading: false });
      return false;
    } catch (err) {
      console.error('Callback handling failed:', err);
      set({
        user: null,
        accessToken: null,
        isLoading: false,
        error: err instanceof Error ? err.message : 'Login failed',
      });
      return false;
    }
  }

  /**
   * Set user after successful auth or token refresh.
   */
  function setUser(user: User, accessToken: string) {
    set({
      user,
      accessToken,
      isLoading: false,
      error: null,
    });
  }

  /**
   * Clear the session.
   */
  function clearSession() {
    set({
      user: null,
      accessToken: null,
      isLoading: false,
      error: null,
    });
  }

  /**
   * Set an error message.
   */
  function setError(error: string) {
    update(s => ({ ...s, error, isLoading: false }));
  }

  /**
   * Set loading state.
   */
  function setLoading(isLoading: boolean) {
    update(s => ({ ...s, isLoading }));
  }

  return {
    subscribe,
    init,
    handleCallback,
    setUser,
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
// Auth Actions
// ============================================================================

/**
 * Check if running in Tauri desktop app.
 */
export function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI__' in window;
}

/**
 * Initiate login flow.
 * Redirects to Zitadel login page.
 */
export async function login(): Promise<void> {
  auth.setLoading(true);
  try {
    const um = getUserManager();
    console.log('Starting login redirect...');
    console.log('Redirect URI:', um.settings.redirect_uri);
    await um.signinRedirect();
  } catch (err) {
    console.error('Login redirect failed:', err);
    auth.setError(err instanceof Error ? err.message : 'Failed to start login');
  }
}

/**
 * Initiate login with a specific identity provider hint.
 * @param idpHint - The identity provider (e.g., 'google')
 */
export async function loginWithProvider(idpHint: string): Promise<void> {
  auth.setLoading(true);
  try {
    const um = getUserManager();
    await um.signinRedirect({
      extraQueryParams: {
        // Zitadel uses 'idp_hint' to skip provider selection
        idp_hint: idpHint,
      },
    });
  } catch (err) {
    console.error('Login redirect failed:', err);
    auth.setError(err instanceof Error ? err.message : 'Failed to start login');
  }
}

/**
 * Login with Google OAuth.
 */
export async function loginWithGoogle(): Promise<void> {
  // For Zitadel, we can pass the Google IdP ID or just redirect and let user choose
  // If you have the Google IdP ID from Zitadel, use: loginWithProvider('google-idp-id')
  return login();
}

/**
 * Handle OAuth callback.
 * Call this on the /auth/callback route.
 */
export async function handleOAuthCallback(): Promise<boolean> {
  return auth.handleCallback();
}

/**
 * Logout the current user.
 */
export async function logout(): Promise<void> {
  try {
    const um = getUserManager();
    await um.signoutRedirect();
  } catch (err) {
    console.error('Logout failed:', err);
    // Clear local state anyway
    auth.clearSession();
  }
}

/**
 * Get the current access token.
 * Returns null if not authenticated.
 */
export function getAccessToken(): string | null {
  return get(auth).accessToken;
}

/**
 * Make an authenticated API request.
 * Automatically adds the access token to the Authorization header.
 */
export async function authFetch(
  url: string,
  options: RequestInit = {}
): Promise<Response> {
  const token = getAccessToken();
  
  const headers = new Headers(options.headers);
  if (token) {
    headers.set('Authorization', `Bearer ${token}`);
  }

  const response = await fetch(url, {
    ...options,
    headers,
  });

  // If 401, the token might be expired
  // oidc-client-ts should handle automatic renewal, but we can trigger manual refresh
  if (response.status === 401 && token) {
    try {
      const um = getUserManager();
      const oidcUser = await um.signinSilent();
      if (oidcUser) {
        // Retry with new token
        headers.set('Authorization', `Bearer ${oidcUser.access_token}`);
        return fetch(url, { ...options, headers });
      }
    } catch (err) {
      console.error('Token refresh failed:', err);
      auth.clearSession();
    }
  }

  return response;
}

// ============================================================================
// Legacy exports for compatibility
// ============================================================================

// These are kept for backward compatibility with existing code
export { login as sendMagicLink }; // Magic link now just opens Zitadel login
export function getAuthProviders() {
  return Promise.resolve({
    google: true,
    github: false,
    email: true,
  });
}
