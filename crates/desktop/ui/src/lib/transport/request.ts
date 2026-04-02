import type { TransportConfig } from './mod';

import { getAccessToken } from '../stores/auth';

export const DEFAULT_API_URL = typeof import.meta !== 'undefined'
  ? ((import.meta as { env?: Record<string, unknown> }).env?.VITE_API_URL as string | undefined) ?? 'http://localhost:3000'
  : 'http://localhost:3000';

function resolveAuthToken(config?: TransportConfig): string | null {
  return config?.getToken?.() ?? config?.apiKey ?? getAccessToken();
}

export function resolveApiBaseUrl(config?: TransportConfig): string {
  return config?.baseUrl ?? DEFAULT_API_URL;
}

export function resolveApiUrl(path: string, config?: TransportConfig): string {
  return `${resolveApiBaseUrl(config)}${path}`;
}

export function createApiHeaders(options?: {
  config?: TransportConfig;
  headers?: HeadersInit;
  contentType?: string | null;
}): Headers {
  const headers = new Headers(options?.headers);

  if (options?.contentType !== null && !headers.has('Content-Type')) {
    headers.set('Content-Type', options?.contentType ?? 'application/json');
  }

  const token = resolveAuthToken(options?.config);
  if (token && !headers.has('Authorization')) {
    headers.set('Authorization', `Bearer ${token}`);
  }

  return headers;
}

export interface ApiRequestOptions extends RequestInit {
  config?: TransportConfig;
  signal?: AbortSignal;
  contentType?: string | null;
}

export async function fetchApi(path: string, options?: ApiRequestOptions): Promise<Response> {
  const response = await fetch(resolveApiUrl(path, options?.config), {
    ...options,
    headers: createApiHeaders({
      config: options?.config,
      headers: options?.headers,
      contentType: options?.contentType,
    }),
    signal: options?.signal,
  });

  if (!response.ok) {
    const errorText = await response.text().catch(() => '');
    throw new Error(`HTTP ${response.status}: ${errorText || response.statusText}`);
  }

  return response;
}

export async function requestApi<T>(path: string, options?: ApiRequestOptions): Promise<T> {
  const response = await fetchApi(path, options);

  if (response.status === 204) {
    return undefined as T;
  }

  return response.json() as Promise<T>;
}
