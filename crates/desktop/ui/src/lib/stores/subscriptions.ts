import { getSubscriptions, addSubscription, removeSubscription } from "../api";
import type { Subscription } from "../types";

class SubscriptionsStore {
  subscriptions = $state<Subscription[]>([]);
  isLoading = $state(false);
  error = $state<string | null>(null);

  async load(): Promise<void> {
    this.isLoading = true;
    this.error = null;
    try {
      this.subscriptions = await getSubscriptions();
      // Persist to localStorage as fallback cache
      try {
        localStorage.setItem("veracity_subscriptions", JSON.stringify(this.subscriptions));
      } catch {}
    } catch (err) {
      // Try localStorage fallback
      try {
        const cached = localStorage.getItem("veracity_subscriptions");
        if (cached) {
          this.subscriptions = JSON.parse(cached);
          return;
        }
      } catch {}
      this.error = err instanceof Error ? err.message : "Failed to load subscriptions";
      console.error("Failed to load subscriptions:", err);
    } finally {
      this.isLoading = false;
    }
  }

  async add(feedUrl: string, name?: string): Promise<void> {
    this.isLoading = true;
    try {
      await addSubscription(feedUrl, name || feedUrl);
      await this.load();
    } finally {
      this.isLoading = false;
    }
  }

  async addFromCatalog(name: string, url: string, category: string): Promise<void> {
    this.isLoading = true;
    try {
      await addSubscription(url, name, category);
      await this.load();
    } finally {
      this.isLoading = false;
    }
  }

  async remove(id: string): Promise<void> {
    this.isLoading = true;
    try {
      await removeSubscription(id);
      await this.load();
    } finally {
      this.isLoading = false;
    }
  }
}

export const subscriptionsStore = new SubscriptionsStore();
