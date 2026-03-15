import { getAccessToken } from '../stores/auth';

const API_BASE = '/api';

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
  language: string = 'en'
): { abort: () => void; done: Promise<void> } {
  const token = getAccessToken();
  const abortController = new AbortController();

  const done = (async () => {
    try {
      const resp = await fetch(`${API_BASE}/inquiry`, {
        method: 'POST',
        headers: {
          'Content-Type': 'application/json',
          Accept: 'text/event-stream',
          ...(token ? { Authorization: `Bearer ${token}` } : {}),
        },
        body: JSON.stringify({ query, language }),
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
