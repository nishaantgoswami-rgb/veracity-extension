/**
 * Lightweight pushState router for Veracity SPA.
 *
 * No dependencies. Maps URL paths to app state and vice versa.
 *
 * Routes:
 *   /                        → workbench (default)
 *   /inquiry/:id             → workbench with inquiry selected
 *   /workspaces              → workspace library
 *   /workspace/:id           → workspace detail
 *   /monitor                 → monitor page
 *   /settings                → settings
 *   /feed                    → feed/desk view
 */

export type ViewName = 'research' | 'library' | 'workspace_detail' | 'monitor' | 'settings' | 'feed';

export interface Route {
  view: ViewName;
  /** Inquiry, research focus, or investigation ID within the workbench */
  entityId: string | null;
  /** Entity type when in workbench */
  entityType: 'inquiry' | 'research' | 'investigation' | null;
  /** Workspace ID for workspace_detail view */
  workspaceId: string | null;
}

const DEFAULT_ROUTE: Route = {
  view: 'research',
  entityId: null,
  entityType: null,
  workspaceId: null,
};

/** Parse a pathname into a Route. */
export function parseRoute(pathname: string): Route {
  const path = pathname.replace(/\/+$/, '') || '/';
  const segments = path.split('/').filter(Boolean);

  if (segments.length === 0) return { ...DEFAULT_ROUTE };

  switch (segments[0]) {
    case 'inquiry':
      return {
        view: 'research',
        entityId: segments[1] || null,
        entityType: 'inquiry',
        workspaceId: null,
      };
    case 'research':
      return {
        view: 'research',
        entityId: segments[1] || null,
        entityType: 'research',
        workspaceId: null,
      };
    case 'investigation':
      return {
        view: 'research',
        entityId: segments[1] || null,
        entityType: 'investigation',
        workspaceId: null,
      };
    case 'workspaces':
      return {
        view: 'library',
        entityId: null,
        entityType: null,
        workspaceId: null,
      };
    case 'workspace':
      return {
        view: 'workspace_detail',
        entityId: null,
        entityType: null,
        workspaceId: segments[1] || null,
      };
    case 'monitor':
      return {
        view: 'monitor',
        entityId: null,
        entityType: null,
        workspaceId: null,
      };
    case 'settings':
      return {
        view: 'settings',
        entityId: null,
        entityType: null,
        workspaceId: null,
      };
    case 'feed':
      return {
        view: 'feed',
        entityId: null,
        entityType: null,
        workspaceId: null,
      };
    default:
      return { ...DEFAULT_ROUTE };
  }
}

/** Build a URL path from app state. */
export function buildPath(
  view: ViewName,
  entityType?: 'inquiry' | 'research' | 'investigation' | null,
  entityId?: string | null,
  workspaceId?: string | null,
): string {
  switch (view) {
    case 'research':
      if (entityType && entityId) return `/${entityType}/${encodeURIComponent(entityId)}`;
      return '/';
    case 'library':
      return '/workspaces';
    case 'workspace_detail':
      if (workspaceId) return `/workspace/${encodeURIComponent(workspaceId)}`;
      return '/workspaces';
    case 'monitor':
      return '/monitor';
    case 'settings':
      return '/settings';
    case 'feed':
      return '/feed';
    default:
      return '/';
  }
}

/** Push a new URL without reloading. */
export function navigate(path: string, replace = false) {
  if (path === location.pathname) return;
  if (replace) {
    history.replaceState({}, '', path);
  } else {
    history.pushState({}, '', path);
  }
}

/** Subscribe to popstate (browser back/forward). Returns cleanup function. */
export function onPopState(callback: (route: Route) => void): () => void {
  const handler = () => callback(parseRoute(location.pathname));
  window.addEventListener('popstate', handler);
  return () => window.removeEventListener('popstate', handler);
}
