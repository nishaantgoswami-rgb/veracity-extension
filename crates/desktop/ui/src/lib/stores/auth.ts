/**
 * Authentication state management using Zitadel OIDC.
 * Handles user session, tokens, and subscription status.
 * 
 * Desktop OAuth Flow:
 * 1. User clicks login -> opens system browser with OAuth URL
 * 2. User authenticates in browser
 * 3. Browser redirects to veracity://auth/callback?code=...
 * 4. Tauri deep-link plugin intercepts and sends to app
 * 5. App exchanges code for tokens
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

// Desktop uses custom URL scheme in production, localhost in dev
const DESKTOP_REDIRECT_URI_PROD = 'veracity://auth/callback';
const DESKTOP_REDIRECT_URI_DEV = 'http://localhost:1420/auth/callback';
const WEB_REDIRECT_URI = 'http://localhost:1420/auth/callback';
const POST_LOGOUT_URI = 'http://localhost:1420';

// In dev mode, use localhost redirect (works with BroadcastChannel)
// In production, use custom URL scheme
function isDevMode(): boolean {
  // Dev mode uses http://localhost:1420, production uses tauri://localhost
  return typeof window !== 'undefined' && window.location.protocol === 'http:';
}

function getDesktopRedirectUri(): string {
  // In dev mode, use localhost since custom URL scheme isn't registered
  // In production, the deep-link plugin handles veracity:// URLs
  return isDevMode() ? DESKTOP_REDIRECT_URI_DEV : DESKTOP_REDIRECT_URI_PROD;
}

// Determine redirect URI based on environment
function getRedirectUri(): string {
  if (typeof window !== 'undefined' && '__TAURI__' in window) {
    return getDesktopRedirectUri();
  }
  return WEB_REDIRECT_URI;
}

const REDIRECT_URI = typeof window !== 'undefined' ? getRedirectUri() : WEB_REDIRECT_URI;

// Log on module load
if (typeof window !== 'undefined') {
  console.log('=== AUTH DEBUG ===');
  console.log('window.location.origin:', window.location.origin);
  console.log('window.location.href:', window.location.href);
  console.log('REDIRECT_URI:', REDIRECT_URI);
  console.log('CLIENT_ID:', CLIENT_ID);
  console.log('isTauri:', '__TAURI__' in window);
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
      // Check if we're handling a web callback
      if (window.location.pathname === '/auth/callback') {
        // Will be handled by handleCallback
        update(s => ({ ...s, isLoading: false }));
        return;
      }
      
      // Desktop: Check for stored session from deep-link OAuth
      if (isTauri()) {
        const storedUser = localStorage.getItem('veracity.user');
        const storedToken = localStorage.getItem('veracity.access_token');
        
        if (storedUser && storedToken) {
          try {
            const user = JSON.parse(storedUser) as User;
            set({
              user,
              accessToken: storedToken,
              isLoading: false,
              error: null,
            });
            console.log('Restored desktop session for:', user.email);
            return;
          } catch (e) {
            console.error('Failed to parse stored user:', e);
            // Clear invalid data
            localStorage.removeItem('veracity.user');
            localStorage.removeItem('veracity.access_token');
          }
        }
        
        // No stored session
        set({ ...initialState, isLoading: false });
        return;
      }
      
      // Web: Use oidc-client-ts
      const um = getUserManager();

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
   * Used for web and desktop dev mode (WebView redirect flow).
   * Desktop production uses deep-link callbacks via handleDeepLinkCallback().
   */
  async function handleCallback(): Promise<boolean> {
    update(s => ({ ...s, isLoading: true, error: null }));
    
    try {
      const params = new URLSearchParams(window.location.search);
      const error = params.get('error');
      
      if (error) {
        throw new Error(params.get('error_description') || error);
      }
      
      // Use oidc-client-ts to handle the callback
      const um = getUserManager();
      const oidcUser = await um.signinRedirectCallback();
      
      if (oidcUser) {
        const user = mapOidcUser(oidcUser);
        
        // For Tauri, also store in our own localStorage for session persistence
        if (isTauri()) {
          localStorage.setItem('veracity.access_token', oidcUser.access_token);
          localStorage.setItem('veracity.refresh_token', oidcUser.refresh_token || '');
          localStorage.setItem('veracity.user', JSON.stringify(user));
        }
        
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
 * Generate a random string for state/nonce.
 */
function generateRandomString(length: number = 32): string {
  const chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';
  const array = new Uint8Array(length);
  crypto.getRandomValues(array);
  return Array.from(array, byte => chars[byte % chars.length]).join('');
}

/**
 * Generate PKCE code verifier and challenge.
 */
async function generatePKCE(): Promise<{ verifier: string; challenge: string }> {
  const verifier = generateRandomString(64);
  const encoder = new TextEncoder();
  const data = encoder.encode(verifier);
  const digest = await crypto.subtle.digest('SHA-256', data);
  const challenge = btoa(String.fromCharCode(...new Uint8Array(digest)))
    .replace(/\+/g, '-')
    .replace(/\//g, '_')
    .replace(/=+$/, '');
  return { verifier, challenge };
}

/**
 * Initiate login flow.
 * Desktop: Opens system browser with loopback server callback
 * Web: Redirects to Zitadel login page.
 */
export async function login(): Promise<void> {
  auth.setLoading(true);
  try {
    if (isTauri()) {
      // Desktop: Use loopback server for OAuth callback
      const { startOAuthServer } = await import('../api');
      const { open } = await import('@tauri-apps/plugin-shell');
      const { listen } = await import('@tauri-apps/api/event');
      
      // Start loopback server and get port
      const port = await startOAuthServer();
      const redirectUri = `http://127.0.0.1:${port}/callback`;
      console.log('Started OAuth loopback server on port:', port);
      
      // Generate PKCE
      const pkce = await generatePKCE();
      const state = generateRandomString(32);
      
      // Store for callback verification
      localStorage.setItem('oidc.pkce_verifier', pkce.verifier);
      localStorage.setItem('oidc.state', state);
      localStorage.setItem('oidc.redirect_uri', redirectUri);
      
      // Listen for the callback event from the loopback server
      console.log('Setting up OAuth callback listener for oauth-callback event...');
      const unlisten = await listen<{
        code: string | null;
        state: string | null;
        error: string | null;
        error_description: string | null;
      }>('oauth-callback', async (event) => {
        console.log('=== RECEIVED OAUTH CALLBACK ===');
        console.log('Event ID:', event.id);
        console.log('Event name:', event.event);
        console.log('Payload:', JSON.stringify(event.payload, null, 2));
        unlisten(); // Stop listening
        
        const { code, state: returnedState, error, error_description } = event.payload;
        
        if (error) {
          auth.setError(error_description || error);
          return;
        }
        
        if (!code) {
          auth.setError('No authorization code received');
          return;
        }
        
        // Verify state
        const storedState = localStorage.getItem('oidc.state');
        if (returnedState !== storedState) {
          auth.setError('State mismatch - possible CSRF attack');
          return;
        }
        
        // Exchange code for tokens
        await exchangeCodeForTokens(code, redirectUri);
      });
      
      // Build OAuth URL with loopback redirect
      const authUrl = new URL(`${ZITADEL_ISSUER}/oauth/v2/authorize`);
      authUrl.searchParams.set('client_id', CLIENT_ID);
      authUrl.searchParams.set('redirect_uri', redirectUri);
      authUrl.searchParams.set('response_type', 'code');
      authUrl.searchParams.set('scope', 'openid profile email offline_access');
      authUrl.searchParams.set('state', state);
      authUrl.searchParams.set('code_challenge', pkce.challenge);
      authUrl.searchParams.set('code_challenge_method', 'S256');
      authUrl.searchParams.set('prompt', 'select_account'); // Force showing login options
      
      console.log('Opening auth URL in system browser:', authUrl.toString());
      await open(authUrl.toString());
      
      // Loading state will be cleared by the callback handler
    } else {
      // Web: Standard redirect
      const um = getUserManager();
      console.log('Using redirect for OAuth');
      await um.signinRedirect();
    }
  } catch (err) {
    console.error('Login failed:', err);
    auth.setError(err instanceof Error ? err.message : 'Failed to start login');
  }
}

/**
 * Exchange authorization code for tokens (desktop loopback flow).
 */
async function exchangeCodeForTokens(code: string, redirectUri: string): Promise<void> {
  try {
    const storedVerifier = localStorage.getItem('oidc.pkce_verifier');
    if (!storedVerifier) {
      throw new Error('No PKCE verifier found');
    }
    
    console.log('Exchanging code for tokens...');
    
    const tokenResponse = await fetch(`${ZITADEL_ISSUER}/oauth/v2/token`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/x-www-form-urlencoded',
      },
      body: new URLSearchParams({
        grant_type: 'authorization_code',
        client_id: CLIENT_ID,
        code,
        redirect_uri: redirectUri,
        code_verifier: storedVerifier,
      }),
    });
    
    if (!tokenResponse.ok) {
      const errorData = await tokenResponse.json().catch(() => ({}));
      console.error('Token exchange failed:', errorData);
      throw new Error(errorData.error_description || errorData.error || 'Token exchange failed');
    }
    
    const tokens = await tokenResponse.json();
    console.log('Token exchange successful');
    
    // Clear stored PKCE data
    localStorage.removeItem('oidc.pkce_verifier');
    localStorage.removeItem('oidc.state');
    localStorage.removeItem('oidc.redirect_uri');
    
    // Decode ID token to get user info
    const idToken = tokens.id_token;
    const payload = JSON.parse(atob(idToken.split('.')[1]));
    console.log('ID Token payload:', JSON.stringify(payload, null, 2));
    
    // Also fetch userinfo endpoint for complete profile
    let userInfo = payload;
    try {
      const userInfoResponse = await fetch(`${ZITADEL_ISSUER}/oidc/v1/userinfo`, {
        headers: {
          'Authorization': `Bearer ${tokens.access_token}`,
        },
      });
      if (userInfoResponse.ok) {
        userInfo = await userInfoResponse.json();
        console.log('UserInfo response:', JSON.stringify(userInfo, null, 2));
      }
    } catch (e) {
      console.warn('Failed to fetch userinfo, using ID token claims');
    }
    
    const user: User = {
      id: userInfo.sub || payload.sub,
      email: userInfo.email || payload.email || '',
      name: userInfo.name || userInfo.preferred_username || payload.name || payload.preferred_username || null,
      avatar_url: userInfo.picture || payload.picture || null,
      plan: 'free',
    };
    
    // Store tokens for session persistence
    localStorage.setItem('veracity.access_token', tokens.access_token);
    localStorage.setItem('veracity.refresh_token', tokens.refresh_token || '');
    localStorage.setItem('veracity.id_token', tokens.id_token);
    localStorage.setItem('veracity.user', JSON.stringify(user));
    
    auth.setUser(user, tokens.access_token);
    console.log('Login successful for:', user.email || user.name || user.id);
  } catch (err) {
    console.error('Token exchange failed:', err);
    localStorage.removeItem('oidc.pkce_verifier');
    localStorage.removeItem('oidc.state');
    localStorage.removeItem('oidc.redirect_uri');
    auth.setError(err instanceof Error ? err.message : 'Login failed');
  }
}

/**
 * Handle deep-link callback from OAuth flow (desktop only).
 * Called when Tauri receives a veracity://auth/callback URL.
 */
export async function handleDeepLinkCallback(url: string): Promise<boolean> {
  console.log('Handling deep-link callback:', url);
  auth.setLoading(true);
  
  try {
    const parsedUrl = new URL(url);
    const params = parsedUrl.searchParams;
    const code = params.get('code');
    const state = params.get('state');
    const error = params.get('error');
    
    if (error) {
      throw new Error(params.get('error_description') || error);
    }
    
    if (!code) {
      throw new Error('No authorization code received');
    }
    
    // Verify state
    const storedState = localStorage.getItem('oidc.state');
    if (state !== storedState) {
      throw new Error('State mismatch - possible CSRF attack');
    }
    
    // Get stored PKCE verifier
    const storedVerifier = localStorage.getItem('oidc.pkce_verifier');
    if (!storedVerifier) {
      throw new Error('No PKCE verifier found - please try logging in again');
    }
    
    console.log('Exchanging authorization code for tokens...');
    
    // Exchange code for tokens
    // Use the same redirect URI that was used in the authorization request
    const redirectUri = getDesktopRedirectUri();
    const tokenResponse = await fetch(`${ZITADEL_ISSUER}/oauth/v2/token`, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/x-www-form-urlencoded',
      },
      body: new URLSearchParams({
        grant_type: 'authorization_code',
        client_id: CLIENT_ID,
        code,
        redirect_uri: redirectUri,
        code_verifier: storedVerifier,
      }),
    });
    
    if (!tokenResponse.ok) {
      const errorData = await tokenResponse.json().catch(() => ({}));
      console.error('Token exchange failed:', errorData);
      throw new Error(errorData.error_description || errorData.error || 'Token exchange failed');
    }
    
    const tokens = await tokenResponse.json();
    console.log('Token exchange successful');
    
    // Clear stored PKCE data
    localStorage.removeItem('oidc.pkce_verifier');
    localStorage.removeItem('oidc.state');
    
    // Decode ID token to get user info
    const idToken = tokens.id_token;
    const payload = JSON.parse(atob(idToken.split('.')[1]));
    console.log('ID Token payload:', JSON.stringify(payload, null, 2));
    
    // Also fetch userinfo endpoint for complete profile
    let userInfo = payload;
    try {
      const userInfoResponse = await fetch(`${ZITADEL_ISSUER}/oidc/v1/userinfo`, {
        headers: {
          'Authorization': `Bearer ${tokens.access_token}`,
        },
      });
      if (userInfoResponse.ok) {
        userInfo = await userInfoResponse.json();
        console.log('UserInfo response:', JSON.stringify(userInfo, null, 2));
      }
    } catch (e) {
      console.warn('Failed to fetch userinfo, using ID token claims');
    }
    
    const user: User = {
      id: userInfo.sub || payload.sub,
      email: userInfo.email || payload.email || '',
      name: userInfo.name || userInfo.preferred_username || payload.name || payload.preferred_username || null,
      avatar_url: userInfo.picture || payload.picture || null,
      plan: 'free',
    };
    
    // Store tokens for session persistence
    localStorage.setItem('veracity.access_token', tokens.access_token);
    localStorage.setItem('veracity.refresh_token', tokens.refresh_token || '');
    localStorage.setItem('veracity.id_token', tokens.id_token);
    localStorage.setItem('veracity.user', JSON.stringify(user));
    
    auth.setUser(user, tokens.access_token);
    console.log('Login successful for:', user.email || user.name || user.id);
    
    return true;
  } catch (err) {
    console.error('Deep-link callback handling failed:', err);
    // Clear any stored state on error
    localStorage.removeItem('oidc.pkce_verifier');
    localStorage.removeItem('oidc.state');
    auth.setError(err instanceof Error ? err.message : 'Login failed');
    return false;
  }
}

/**
 * Set up deep-link listener for OAuth callbacks (desktop only).
 * Call this once during app initialization.
 * 
 * On macOS: Uses deep-link plugin's onOpenUrl
 * On Linux/Windows: Uses single-instance plugin via Tauri events
 */
export async function setupDeepLinkListener(): Promise<void> {
  if (!isTauri()) {
    return;
  }
  
  console.log('Setting up deep-link listener for OAuth callbacks...');
  
  try {
    // macOS: Uses deep-link plugin directly
    const { onOpenUrl } = await import('@tauri-apps/plugin-deep-link');
    await onOpenUrl((urls) => {
      console.log('Received deep-link URLs (macOS):', urls);
      for (const url of urls) {
        if (url.startsWith('veracity://auth/callback')) {
          handleDeepLinkCallback(url);
          break;
        }
      }
    });
    console.log('Deep-link listener (macOS) registered');
  } catch (err) {
    console.warn('Deep-link plugin onOpenUrl not available:', err);
  }
  
  try {
    // Linux/Windows: Uses single-instance plugin which emits Tauri events
    const { listen } = await import('@tauri-apps/api/event');
    await listen<string>('deep-link-url', (event) => {
      console.log('Received deep-link URL (Linux/Windows):', event.payload);
      if (event.payload.startsWith('veracity://auth/callback')) {
        handleDeepLinkCallback(event.payload);
      }
    });
    console.log('Deep-link listener (Linux/Windows) registered');
  } catch (err) {
    console.warn('Failed to set up Tauri event listener:', err);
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
    if (isTauri()) {
      // Desktop: Clear stored tokens
      localStorage.removeItem('veracity.access_token');
      localStorage.removeItem('veracity.refresh_token');
      localStorage.removeItem('veracity.id_token');
      localStorage.removeItem('veracity.user');
      auth.clearSession();
      console.log('Logged out (desktop)');
    } else {
      // Web: Use oidc-client-ts
      const um = getUserManager();
      await um.signoutRedirect();
    }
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
