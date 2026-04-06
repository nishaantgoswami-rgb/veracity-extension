import type { Inquiry, InquiryMessage, ProgressMessage, ActivityEntry, QueuedQuery } from '../types/inquiry';
import { fetchInquiryHistory, deleteInquiryRemote } from '../api/inquiry';

const STORAGE_KEY = 'veracity_inquiries';
const MAX_INQUIRIES = 30;

function loadFromStorage(): Inquiry[] {
  try {
    // Migrate from old key if needed
    const oldRaw = localStorage.getItem('veracity_threads');
    if (oldRaw) {
      localStorage.setItem('veracity_inquiries', oldRaw);
      localStorage.removeItem('veracity_threads');
    }

    const raw = localStorage.getItem(STORAGE_KEY);
    const parsed: any[] = raw ? JSON.parse(raw) : [];
    // Normalize: handle both frontend shape (camelCase + messages[]) and
    // raw server shape (snake_case + response_text) that may exist in localStorage
    const inquiries: Inquiry[] = parsed.map((item: any) => {
      // If it already has a messages array, it's the frontend shape
      if (Array.isArray(item.messages)) return item as Inquiry;
      // Otherwise, map from raw server shape (snake_case)
      const messages: InquiryMessage[] = [];
      if (item.query) {
        messages.push({
          kind: 'query' as const,
          id: `q_${item.id}`,
          query: item.query,
          ts: new Date(item.created_at || 0).getTime(),
        });
      }
      if (item.response_text) {
        let sources: Array<{ url: string; title: string; snippet?: string }> = [];
        try {
          const p = typeof item.sources === 'string' ? JSON.parse(item.sources) : item.sources;
          if (Array.isArray(p)) sources = p;
        } catch { /* ignore */ }
        messages.push({
          kind: 'chat' as const,
          id: `c_${item.id}`,
          text: item.response_text,
          sources,
          ts: new Date(item.updated_at || item.created_at || 0).getTime(),
        });
      }
      return {
        id: item.id,
        title: item.title || item.query || 'Untitled',
        createdAt: new Date(item.created_at || 0).getTime() || item.createdAt || Date.now(),
        updatedAt: new Date(item.updated_at || item.created_at || 0).getTime() || item.updatedAt || Date.now(),
        messages,
        queue: item.queue || [],
        activeInvestigationId: null,
        workspaceId: item.workspace_id ?? item.workspaceId ?? null,
        focusId: item.focus_id ?? item.focusId ?? null,
      } as Inquiry;
    });
    for (const inquiry of inquiries) {
      if (inquiry.messages.length > 0) {
        const last = inquiry.messages[inquiry.messages.length - 1];
        if (last.kind === 'progress') {
          inquiry.messages.push({
            kind: 'error',
            id: 'err_' + Date.now(),
            message: 'Investigation interrupted.',
            ts: Date.now(),
          });
        }
      }
      inquiry.activeInvestigationId = null;
      // Deduplicate messages by ID (keep last occurrence — it has the most content)
      const seen = new Map<string, number>();
      inquiry.messages.forEach((m, i) => seen.set(m.id, i));
      inquiry.messages = inquiry.messages.filter((m, i) => seen.get(m.id) === i);
      // Remove empty chat messages (leftover streaming placeholders)
      inquiry.messages = inquiry.messages.filter(
        m => m.kind !== 'chat' || (m.kind === 'chat' && 'text' in m && m.text)
      );
    }
    // Purge blank inquiries — they should never be persisted
    return inquiries.filter(i => i.messages.length > 0);
  } catch {
    return [];
  }
}

function persistToStorage(items: Inquiry[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
  } catch {
    try {
      const pruned = items.slice(0, Math.floor(items.length / 2));
      localStorage.setItem(STORAGE_KEY, JSON.stringify(pruned));
    } catch { /* give up */ }
  }
}

class InquiryStore {
  inquiries = $state<Inquiry[]>(loadFromStorage());
  _loaded = $state(false);

  private mutate(fn: (inquiries: Inquiry[]) => Inquiry[]) {
    this.inquiries = fn(this.inquiries);
    persistToStorage(this.inquiries);
  }

  createInquiry(): string {
    const id = 'inq_' + Date.now() + '_' + Math.random().toString(36).slice(2, 6);
    const inquiry: Inquiry = {
      id,
      title: 'New Inquiry',
      createdAt: Date.now(),
      updatedAt: Date.now(),
      messages: [],
      queue: [],
      activeInvestigationId: null,
      workspaceId: null,
      focusId: null,
    };
    this.mutate(inquiries => [inquiry, ...inquiries].slice(0, MAX_INQUIRIES));
    return id;
  }

  addMessage(inquiryId: string, message: InquiryMessage) {
    this.mutate(inquiries => inquiries.map(t => {
      if (t.id !== inquiryId) return t;
      const title = t.title === 'New Inquiry' && message.kind === 'query'
        ? message.query.slice(0, 60)
        : t.title;
      // Upsert: replace existing message with same ID, or append if new
      const existing = t.messages.findIndex(m => m.id === message.id);
      const messages = existing >= 0
        ? t.messages.map((m, i) => i === existing ? message : m)
        : [...t.messages, message];
      return { ...t, title, updatedAt: Date.now(), messages };
    }));
  }

  updateProgressMessage(inquiryId: string, investigationId: string, patch: Partial<ProgressMessage>) {
    this.mutate(inquiries => inquiries.map(t => {
      if (t.id !== inquiryId) return t;
      return {
        ...t,
        updatedAt: Date.now(),
        messages: t.messages.map(m =>
          m.kind === 'progress' && m.investigationId === investigationId
            ? { ...m, ...patch }
            : m
        ),
      };
    }));
  }

  appendActivity(inquiryId: string, investigationId: string, entry: ActivityEntry) {
    this.mutate(inquiries => inquiries.map(t => {
      if (t.id !== inquiryId) return t;
      return {
        ...t,
        messages: t.messages.map(m =>
          m.kind === 'progress' && m.investigationId === investigationId
            ? { ...m, activities: [...m.activities, entry] }
            : m
        ),
      };
    }));
  }

  setActiveInvestigation(inquiryId: string, investigationId: string | null) {
    this.mutate(inquiries => inquiries.map(t =>
      t.id === inquiryId ? { ...t, activeInvestigationId: investigationId } : t
    ));
  }

  enqueue(inquiryId: string, item: QueuedQuery) {
    this.mutate(inquiries => inquiries.map(t =>
      t.id === inquiryId ? { ...t, queue: [...t.queue, item] } : t
    ));
  }

  dequeue(inquiryId: string): QueuedQuery | null {
    let result: QueuedQuery | null = null;
    this.mutate(inquiries => inquiries.map(t => {
      if (t.id !== inquiryId || t.queue.length === 0) return t;
      result = t.queue[0];
      return { ...t, queue: t.queue.slice(1) };
    }));
    return result;
  }

  removeMessagesAfter(inquiryId: string, messageId: string) {
    this.mutate(inquiries => inquiries.map(t => {
      if (t.id !== inquiryId) return t;
      const idx = t.messages.findIndex(m => m.id === messageId);
      if (idx === -1) return t;
      return { ...t, messages: t.messages.slice(0, idx + 1) };
    }));
  }

  updateInquiryId(oldId: string, newId: string) {
    this.mutate(inquiries => inquiries.map(inq =>
      inq.id === oldId ? { ...inq, id: newId } : inq
    ));
  }

  deleteInquiry(inquiryId: string) {
    this.mutate(inquiries => inquiries.filter(t => t.id !== inquiryId));
    deleteInquiryRemote(inquiryId);
  }

  setWorkspaceId(inquiryId: string, workspaceId: string | null) {
    this.mutate(inquiries => inquiries.map(inq =>
      inq.id === inquiryId ? { ...inq, workspaceId } : inq
    ));
  }

  setFocusId(inquiryId: string, focusId: string | null) {
    this.mutate(inquiries => inquiries.map(inq =>
      inq.id === inquiryId ? { ...inq, focusId } : inq
    ));
  }

  async loadFromServer() {
    try {
      const serverData = await fetchInquiryHistory();
      // Transform server shape (snake_case, flat) into frontend Inquiry shape
      const mapped: Inquiry[] = serverData.map((s: any) => {
        const messages: InquiryMessage[] = [];
        // Reconstruct messages from server response_text/sources
        if (s.query) {
          messages.push({
            kind: 'query' as const,
            id: `q_${s.id}`,
            query: s.query,
            ts: new Date(s.created_at).getTime(),
          });
        }
        if (s.response_text) {
          let sources: Array<{ url: string; title: string; snippet?: string }> = [];
          try {
            const parsed = typeof s.sources === 'string' ? JSON.parse(s.sources) : s.sources;
            if (Array.isArray(parsed)) sources = parsed;
          } catch { /* ignore */ }
          messages.push({
            kind: 'chat' as const,
            id: `c_${s.id}`,
            text: s.response_text,
            sources,
            ts: new Date(s.updated_at || s.created_at).getTime(),
          });
        }
        return {
          id: s.id,
          title: s.title || s.query || 'Untitled',
          createdAt: new Date(s.created_at).getTime(),
          updatedAt: new Date(s.updated_at || s.created_at).getTime(),
          messages,
          queue: [],
          activeInvestigationId: null,
          workspaceId: s.workspace_id || null,
          focusId: s.focus_id || null,
        };
      });
      this.inquiries = mapped;
      persistToStorage(this.inquiries);
      this._loaded = true;
    } catch {
      // Offline — keep localStorage cache as fallback
      this._loaded = true;
    }
  }

  clear() {
    this.inquiries = [];
    persistToStorage([]);
  }
}

export const inquiryStore = new InquiryStore();
