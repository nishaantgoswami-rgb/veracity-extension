import { writable } from 'svelte/store';
import type { Thread, ThreadMessage, ProgressMessage, ActivityEntry, QueuedQuery } from '../types/thread';
import type { InvestigationPhase } from '../types/investigation';

const STORAGE_KEY = 'veracity_threads';
const MAX_THREADS = 30;

// Load from localStorage
function loadFromStorage(): Thread[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    const threads: Thread[] = raw ? JSON.parse(raw) : [];
    // Recovery: if last message is 'progress', mark as interrupted; clear stale active state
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

function createThreadStore() {
  const { subscribe, update, set } = writable<Thread[]>(loadFromStorage());

  // Helper to update and persist
  function mutate(fn: (threads: Thread[]) => Thread[]) {
    update(threads => {
      const next = fn(threads);
      persistToStorage(next);
      return next;
    });
  }

  return {
    subscribe,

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
      mutate(threads => [thread, ...threads].slice(0, MAX_THREADS));
      return id;
    },

    addMessage(threadId: string, message: ThreadMessage) {
      mutate(threads => threads.map(t => {
        if (t.id !== threadId) return t;
        // Auto-title from first query
        const title = t.title === 'New Investigation' && message.kind === 'query'
          ? message.query.slice(0, 60)
          : t.title;
        return { ...t, title, updatedAt: Date.now(), messages: [...t.messages, message] };
      }));
    },

    updateProgressMessage(threadId: string, investigationId: string, patch: Partial<ProgressMessage>) {
      mutate(threads => threads.map(t => {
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
    },

    appendActivity(threadId: string, investigationId: string, entry: ActivityEntry) {
      mutate(threads => threads.map(t => {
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
    },

    setActiveInvestigation(threadId: string, investigationId: string | null) {
      mutate(threads => threads.map(t =>
        t.id === threadId ? { ...t, activeInvestigationId: investigationId } : t
      ));
    },

    enqueue(threadId: string, item: QueuedQuery) {
      mutate(threads => threads.map(t =>
        t.id === threadId ? { ...t, queue: [...t.queue, item] } : t
      ));
    },

    dequeue(threadId: string): QueuedQuery | null {
      let result: QueuedQuery | null = null;
      mutate(threads => threads.map(t => {
        if (t.id !== threadId || t.queue.length === 0) return t;
        result = t.queue[0];
        return { ...t, queue: t.queue.slice(1) };
      }));
      return result;
    },

    removeMessagesAfter(threadId: string, messageId: string) {
      // Remove all messages AFTER the given message ID (keeps the message itself)
      mutate(threads => threads.map(t => {
        if (t.id !== threadId) return t;
        const idx = t.messages.findIndex(m => m.id === messageId);
        if (idx === -1) return t;
        return { ...t, messages: t.messages.slice(0, idx + 1) };
      }));
    },

    deleteThread(threadId: string) {
      mutate(threads => threads.filter(t => t.id !== threadId));
    },

    clear() {
      set([]);
      persistToStorage([]);
    },
  };
}

export const threadStore = createThreadStore();
