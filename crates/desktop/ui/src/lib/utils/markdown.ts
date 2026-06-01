// Centralized markdown rendering + HTML sanitization.
//
// Untrusted content (LLM output, scraped web text, user input) flows into these
// helpers and is rendered with {@html}. Without sanitization a malicious page the
// engine scraped could inject `<img onerror=...>` / `<script>` that executes in the
// Tauri webview and reaches `window.__TAURI__.invoke`. Every {@html} sink MUST go
// through this module so the output is DOMPurify-sanitized. (C5 / Veracity-9e4q)
import DOMPurify from 'dompurify';
import { marked } from 'marked';

marked.setOptions({ breaks: true, gfm: true });

/** Escape a string for safe interpolation inside an HTML attribute value. */
export function escapeAttr(value: string | null | undefined): string {
  return String(value ?? '')
    .replace(/&/g, '&amp;')
    .replace(/"/g, '&quot;')
    .replace(/'/g, '&#39;')
    .replace(/</g, '&lt;')
    .replace(/>/g, '&gt;');
}

/** Sanitize an already-assembled HTML string for safe use with {@html}. */
export function sanitizeHtml(html: string): string {
  return DOMPurify.sanitize(html);
}

/** Render untrusted markdown to sanitized HTML safe for {@html}. */
export function renderMarkdown(text: string | null | undefined): string {
  if (!text) return '';
  const raw = marked.parse(text, { async: false }) as string;
  return DOMPurify.sanitize(raw);
}
