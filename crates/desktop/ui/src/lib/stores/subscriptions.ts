/**
 * Subscription store for managing feed subscriptions and cleanup functions.
 *
 * This store provides:
 * - Feed subscription management (add, remove, update subscriptions)
 * - Tracking of unsubscribe functions for event listeners
 * - Cleanup of all subscriptions on app unload
 */

import { writable, derived, get } from 'svelte/store';
import type { Subscription } from '../types';

// ============================================================================
// Types
// ============================================================================

export interface SubscriptionsState {
  subscriptions: Subscription[];
  selectedSubscriptionId: string | null;
  isLoading: boolean;
  error: string | null;
}

// Type for an unsubscribe function
export type UnsubscribeFn = () => void;

// ============================================================================
// Store
// ============================================================================

function createSubscriptionsStore() {
  const initialState: SubscriptionsState = {
    subscriptions: [],
    selectedSubscriptionId: null,
    isLoading: false,
    error: null,
  };

  const { subscribe, set, update } = writable<SubscriptionsState>(initialState);

  // Track unsubscribe functions for cleanup
  const unsubscribeFunctions: Map<string, UnsubscribeFn> = new Map();

  /**
   * Set subscriptions from external source (e.g., loaded from API/database).
   */
  function setSubscriptions(subscriptions: Subscription[]) {
    update(state => ({
      ...state,
      subscriptions,
      isLoading: false,
      error: null,
    }));
  }

  /**
   * Add a new subscription.
   */
  function addSubscription(subscription: Subscription) {
    update(state => ({
      ...state,
      subscriptions: [...state.subscriptions, subscription],
    }));
  }

  /**
   * Update an existing subscription.
   */
  function updateSubscription(id: string, updates: Partial<Subscription>) {
    update(state => ({
      ...state,
      subscriptions: state.subscriptions.map(sub =>
        sub.id === id ? { ...sub, ...updates } : sub
      ),
    }));
  }

  /**
   * Remove a subscription by ID.
   */
  function removeSubscription(id: string) {
    update(state => ({
      ...state,
      subscriptions: state.subscriptions.filter(sub => sub.id !== id),
      // Clear selection if removed subscription was selected
      selectedSubscriptionId: state.selectedSubscriptionId === id
        ? null
        : state.selectedSubscriptionId,
    }));
  }

  /**
   * Select a subscription by ID.
   */
  function selectSubscription(id: string | null) {
    update(state => ({
      ...state,
      selectedSubscriptionId: id,
    }));
  }

  /**
   * Set loading state.
   */
  function setLoading(isLoading: boolean) {
    update(state => ({ ...state, isLoading }));
  }

  /**
   * Set error state.
   */
  function setError(error: string | null) {
    update(state => ({ ...state, error, isLoading: false }));
  }

  /**
   * Register an unsubscribe function for cleanup.
   * @param id - Unique identifier for this subscription
   * @param fn - Unsubscribe/cleanup function
   */
  function registerUnsubscribe(id: string, fn: UnsubscribeFn) {
    unsubscribeFunctions.set(id, fn);
  }

  /**
   * Unregister an unsubscribe function.
   * @param id - Unique identifier for the subscription to remove
   */
  function unregisterUnsubscribe(id: string) {
    const fn = unsubscribeFunctions.get(id);
    if (fn) {
      fn();
      unsubscribeFunctions.delete(id);
    }
  }

  /**
   * Get an unsubscribe function by ID.
   */
  function getUnsubscribe(id: string): UnsubscribeFn | undefined {
    return unsubscribeFunctions.get(id);
  }

  /**
   * Clean up all registered subscriptions.
   * Calls all unsubscribe functions and clears the registry.
   */
  function cleanupAll() {
    console.log(`Cleaning up ${unsubscribeFunctions.size} subscription(s)...`);
    for (const [id, fn] of unsubscribeFunctions) {
      try {
        fn();
      } catch (err) {
        console.error(`Error cleaning up subscription "${id}":`, err);
      }
    }
    unsubscribeFunctions.clear();
    console.log('All subscriptions cleaned up');
  }

  /**
   * Clean up a specific subscription by ID.
   * Removes the subscription and calls its unsubscribe function if exists.
   */
  function cleanupSubscription(id: string) {
    // Remove the subscription data
    update(state => ({
      ...state,
      subscriptions: state.subscriptions.filter(sub => sub.id !== id),
      selectedSubscriptionId: state.selectedSubscriptionId === id
        ? null
        : state.selectedSubscriptionId,
    }));

    // Call the unsubscribe function if registered
    const fn = unsubscribeFunctions.get(id);
    if (fn) {
      try {
        fn();
      } catch (err) {
        console.error(`Error cleaning up subscription "${id}":`, err);
      }
      unsubscribeFunctions.delete(id);
    }
  }

  /**
   * Reset store to initial state and cleanup all subscriptions.
   */
  function reset() {
    cleanupAll();
    set(initialState);
  }

  return {
    subscribe,

    // Subscription management
    setSubscriptions,
    addSubscription,
    updateSubscription,
    removeSubscription,
    selectSubscription,
    setLoading,
    setError,

    // Unsubscribe/cleanup management
    registerUnsubscribe,
    unregisterUnsubscribe,
    getUnsubscribe,
    cleanupAll,
    cleanupSubscription,
    reset,
  };
}

export const subscriptions = createSubscriptionsStore();

// ============================================================================
// Derived Stores
// ============================================================================

export const subscriptionsList = derived(
  subscriptions,
  $subscriptions => $subscriptions.subscriptions
);

export const selectedSubscriptionId = derived(
  subscriptions,
  $subscriptions => $subscriptions.selectedSubscriptionId
);

export const selectedSubscription = derived(
  subscriptions,
  $subscriptions => $subscriptions.subscriptions.find(
    sub => sub.id === $subscriptions.selectedSubscriptionId
  ) ?? null
);

export const activeSubscriptions = derived(
  subscriptions,
  $subscriptions => $subscriptions.subscriptions.filter(sub => sub.is_active)
);

export const subscriptionCount = derived(
  subscriptions,
  $subscriptions => $subscriptions.subscriptions.length
);

export const isLoadingSubscriptions = derived(
  subscriptions,
  $subscriptions => $subscriptions.isLoading
);

export const subscriptionsError = derived(
  subscriptions,
  $subscriptions => $subscriptions.error
);

// ============================================================================
// Utility Functions
// ============================================================================

/**
 * Find a subscription by ID.
 */
export function getSubscriptionById(id: string): Subscription | undefined {
  return get(subscriptions).subscriptions.find(sub => sub.id === id);
}

/**
 * Check if a subscription exists by feed URL.
 */
export function hasSubscriptionByUrl(feedUrl: string): boolean {
  return get(subscriptions).subscriptions.some(sub => sub.feed_url === feedUrl);
}

/**
 * Get subscriptions filtered by source type.
 */
export function getSubscriptionsBySourceType(sourceType: string): Subscription[] {
  return get(subscriptions).subscriptions.filter(
    sub => sub.source_type === sourceType
  );
}

/**
 * Get subscriptions filtered by tag.
 */
export function getSubscriptionsByTag(tag: string): Subscription[] {
  return get(subscriptions).subscriptions.filter(
    sub => sub.tags.includes(tag)
  );
}
