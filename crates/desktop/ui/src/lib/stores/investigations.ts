import { writable } from 'svelte/store';
import type { InvestigationResult, InvestigationDepth } from '../types/investigation';

const STORAGE_KEY = 'veracity_investigations';
const MAX_SAVED = 50;

export interface SavedInvestigation {
  id: string;
  query: string;
  depth: InvestigationDepth;
  timestamp: number;
  claimCount: number;
  sourceCount: number;
  result: InvestigationResult;
}

function loadFromStorage(): SavedInvestigation[] {
  try {
    const raw = localStorage.getItem(STORAGE_KEY);
    return raw ? JSON.parse(raw) : [];
  } catch {
    return [];
  }
}

function persistToStorage(items: SavedInvestigation[]) {
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(items));
  } catch {
    // localStorage full — prune oldest half and retry
    try {
      const pruned = items.slice(0, Math.floor(items.length / 2));
      localStorage.setItem(STORAGE_KEY, JSON.stringify(pruned));
    } catch {
      // Give up silently
    }
  }
}

function createInvestigationsStore() {
  const { subscribe, update, set } = writable<SavedInvestigation[]>(loadFromStorage());

  return {
    subscribe,

    save(result: InvestigationResult) {
      update(items => {
        const entry: SavedInvestigation = {
          id: result.investigation_id,
          query: result.query,
          depth: result.depth,
          timestamp: Date.now(),
          claimCount: result.claims?.length ?? 0,
          sourceCount: result.sources?.length ?? 0,
          result,
        };

        // Replace if same ID exists, otherwise prepend
        const filtered = items.filter(i => i.id !== entry.id);
        const next = [entry, ...filtered].slice(0, MAX_SAVED);
        persistToStorage(next);
        return next;
      });
    },

    remove(id: string) {
      update(items => {
        const next = items.filter(i => i.id !== id);
        persistToStorage(next);
        return next;
      });
    },

    clear() {
      set([]);
      persistToStorage([]);
    },
  };
}

export const investigations = createInvestigationsStore();
