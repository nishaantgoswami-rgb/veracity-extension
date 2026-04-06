import { getAccessToken } from '../stores/auth';
import type { Inquiry } from '../types/inquiry';

const API_BASE = '/api';

// ── Inquiry SSE streaming ─────────────────────────────────────────────────────

export interface InquirySource {
  url: string;
  title: string;
  snippet?: string;
}

export interface InquiryStreamCallbacks {
  onStart?: (inquiryId: string) => void;
  onSearchResults?: (results: InquirySource[]) => void;
  onChunk?: (text: string) => void;
  onComplete?: (response: string, sources: InquirySource[]) => void;
  onError?: (message: string) => void;
}

export function streamInquiry(
  query: string,
  callbacks: InquiryStreamCallbacks,
  language: string = 'en',
  inquiryId?: string
): { abort: () => void; done: Promise<void> } {
  const token = getAccessToken();
  const abortController = new AbortController();

  const done = (async () => {
    try {
      const body: Record<string, string> = { query, language };
      if (inquiryId) body.inquiry_id = inquiryId;

      const resp = await fetch(`${API_BASE}/inquiry`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Accept: 'text/event-stream',
          ...(token ? { Authorization: `Bearer ${token}` } : {}),
        },
        body: JSON.stringify(body),
        signal: abortController.signal,
      });

      if (!resp.ok) {
        callbacks.onError?.(`Request failed: ${resp.statusText}`);
        return;
      }

      // Parse SSE stream
      const reader = resp.body?.getReader();
      if (!reader) {
        callbacks.onError?.('No response body');
        return;
      }

      const decoder = new TextDecoder();
      let buffer = '';

      while (true) {
        const { done: readerDone, value } = await reader.read();
        if (readerDone) break;

        buffer += decoder.decode(value, { stream: true });
        const lines = buffer.split('\n');
        buffer = lines.pop() ?? '';

        let currentEvent = '';
        let currentData = '';

        for (const line of lines) {
          if (line.startsWith('event: ')) {
            currentEvent = line.slice(7).trim();
          } else if (line.startsWith('data: ')) {
            currentData = line.slice(6);
          } else if (line === '' && currentEvent) {
            try {
              const data = JSON.parse(currentData);
              switch (currentEvent) {
                case 'inquiry_start':
                  callbacks.onStart?.(data.inquiry_id);
                  break;
                case 'search_results':
                  callbacks.onSearchResults?.(data.results);
                  break;
                case 'inquiry_chunk':
                  callbacks.onChunk?.(data.text);
                  break;
                case 'inquiry_complete':
                  callbacks.onComplete?.(data.response, data.sources);
                  break;
                case 'inquiry_error':
                  callbacks.onError?.(data.message);
                  break;
              }
            } catch {
              /* skip malformed */
            }
            currentEvent = '';
            currentData = '';
          }
        }
      }
    } catch (err) {
      if ((err as Error).name !== 'AbortError') {
        callbacks.onError?.(`Stream error: ${(err as Error).message}`);
      }
    }
  })();

  return { abort: () => abortController.abort(), done };
}

// ── Inquiry CRUD API ──────────────────────────────────────────────────────────

/**
 * Fetch paginated inquiry history.
 */
export async function fetchInquiryHistory(limit = 30, offset = 0): Promise<Inquiry[]> {
  const token = getAccessToken();
  const res = await fetch(`${API_BASE}/inquiries?limit=${limit}&offset=${offset}`, {
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });
  if (!res.ok) throw new Error(`Inquiry fetch failed: ${res.status}`);
  return res.json();
}

/**
 * Fetch a single inquiry by ID.
 */
export async function fetchInquiry(id: string): Promise<Inquiry | null> {
  const token = getAccessToken();
  const res = await fetch(`${API_BASE}/inquiries/${encodeURIComponent(id)}`, {
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });
  if (!res.ok) return null;
  return res.json();
}

/**
 * Delete an inquiry by ID.
 */
export async function deleteInquiryRemote(id: string): Promise<boolean> {
  const token = getAccessToken();
  const res = await fetch(`${API_BASE}/inquiries/${encodeURIComponent(id)}`, {
    method: 'DELETE',
    headers: {
      ...(token ? { Authorization: `Bearer ${token}` } : {}),
    },
  });
  return res.ok;
}
