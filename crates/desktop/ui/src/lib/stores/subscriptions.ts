import { writable, get } from 'svelte/store';
import { getSubscriptions, addSubscription, removeSubscription } from "../api";
import type { Subscription } from "../types";

// Main subscriptions store
export const subscriptions = writable<Subscription[]>([]);

// Loading state
export const subscriptionsLoading = writable(false);

// Error state
export const subscriptionsError = writable<string | null>(null);

// Convenience object for methods
export const subscriptionsStore = {
  subscriptions,
  isLoading: subscriptionsLoading,
  error: subscriptionsError,

  async load(): Promise<void> {
    subscriptionsLoading.set(true);
    subscriptionsError.set(null);
    try {
      const data = await getSubscriptions();
      subscriptions.set(data);
      try {
        localStorage.setItem("veracity_subscriptions", JSON.stringify(data));
      } catch {}
    } catch (err) {
      try {
        const cached = localStorage.getItem("veracity_subscriptions");
        if (cached) {
          subscriptions.set(JSON.parse(cached));
          subscriptionsLoading.set(false);
          return;
        }
      } catch {}
      subscriptionsError.set(err instanceof Error ? err.message : "Failed to load subscriptions");
    } finally {
      subscriptionsLoading.set(false);
    }
  },

  async add(feedUrl: string, name?: string): Promise<void> {
    subscriptionsLoading.set(true);
    try {
      await addSubscription(feedUrl, name || feedUrl);
      await this.load();
    } finally {
      subscriptionsLoading.set(false);
    }
  },

  async addFromCatalog(name: string, url: string, category: string): Promise<void> {
    subscriptionsLoading.set(true);
    try {
      await addSubscription(url, name, category);
      await this.load();
    } finally {
      subscriptionsLoading.set(false);
    }
  },

  async remove(id: string): Promise<void> {
    subscriptionsLoading.set(true);
    try {
      await removeSubscription(id);
      await this.load();
    } finally {
      subscriptionsLoading.set(false);
    }
  }
};
