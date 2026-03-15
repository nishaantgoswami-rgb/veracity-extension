import type { Thread, ThreadMessage, ProgressMessage, ActivityEntry, QueuedQuery } from '../types/thread';
import type { InvestigationPhase } from '../types/investigation';

const STORAGE_KEY = 'veracity_threads';
const MAX_THREADS = 30;

function loadFromStorage(): Thread[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    const threads: Thread[] = raw ? JSON.parse(raw) : [];
    for (const thread of threads) {
      if (thread.messages.length > 0) {
        const last = thread.messages[thread.messages.length - 1];
        if (last.kind === 'progress') {
          thread.messages.push({
            kind: 'error',
            id: 'err_' + Date.now(),
            message: 'Investigation interrupted.',
            ts: Date.now(),
          });
        }
      }
      thread.activeInvestigationId = null;
    }
    return threads;
  } catch {
    return [];
  }
}

function persistToStorage(items: Thread[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
  } catch {
    try {
      const pruned = items.slice(0, Math.floor(items.length / 2));
      localStorage.setItem(STORAGE_KEY, JSON.stringify(pruned));
    } catch { /* give up */ }
  }
}

class ThreadStore {
  threads = $state<Thread[]>(loadFromStorage());

  private mutate(fn: (threads: Thread[]) => Thread[]) {
    this.threads = fn(this.threads);
    persistToStorage(this.threads);
  }

  createThread(): string {
    const id = 'thr_' + Date.now() + '_' + Math.random().toString(36).slice(2, 6);
    const thread: Thread = {
      id,
      title: 'New Investigation',
      createdAt: Date.now(),
      updatedAt: Date.now(),
      messages: [],
      queue: [],
      activeInvestigationId: null,
    };
    this.mutate(threads => [thread, ...threads].slice(0, MAX_THREADS));
    return id;
  }

  addMessage(threadId: string, message: ThreadMessage) {
    this.mutate(threads => threads.map(t => {
      if (t.id !== threadId) return t;
      const title = t.title === 'New Investigation' && message.kind === 'query'
        ? message.query.slice(0, 60)
        : t.title;
      return { ...t, title, updatedAt: Date.now(), messages: [...t.messages, message] };
    }));
  }

  updateProgressMessage(threadId: string, investigationId: string, patch: Partial<ProgressMessage>) {
    this.mutate(threads => threads.map(t => {
      if (t.id !== threadId) return t;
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

  appendActivity(threadId: string, investigationId: string, entry: ActivityEntry) {
    this.mutate(threads => threads.map(t => {
      if (t.id !== threadId) return t;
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

  setActiveInvestigation(threadId: string, investigationId: string | null) {
    this.mutate(threads => threads.map(t =>
      t.id === threadId ? { ...t, activeInvestigationId: investigationId } : t
    ));
  }

  enqueue(threadId: string, item: QueuedQuery) {
    this.mutate(threads => threads.map(t =>
      t.id === threadId ? { ...t, queue: [...t.queue, item] } : t
    ));
  }

  dequeue(threadId: string): QueuedQuery | null {
    let result: QueuedQuery | null = null;
    this.mutate(threads => threads.map(t => {
      if (t.id !== threadId || t.queue.length === 0) return t;
      result = t.queue[0];
      return { ...t, queue: t.queue.slice(1) };
    }));
    return result;
  }

  removeMessagesAfter(threadId: string, messageId: string) {
    this.mutate(threads => threads.map(t => {
      if (t.id !== threadId) return t;
      const idx = t.messages.findIndex(m => m.id === messageId);
      if (idx === -1) return t;
      return { ...t, messages: t.messages.slice(0, idx + 1) };
    }));
  }

  deleteThread(threadId: string) {
    this.mutate(threads => threads.filter(t => t.id !== threadId));
  }

  clear() {
    this.threads = [];
    persistToStorage([]);
  }
}

export const threadStore = new ThreadStore();
