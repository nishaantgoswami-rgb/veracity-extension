/**
 * Tauri API wrapper for invoking Rust commands.
 * Maps to commands defined in crates/desktop/src-tauri/src/main.rs
 */

import { invoke } from '@tauri-apps/api/core';
import type { FeedItem, FeedMetadata, ScrapedContent, Article, Subscription } from './types';

// ============================================================================
// Feed Operations
// ============================================================================

/**
 * Fetch items from an RSS/Atom feed.
 * @param url - The feed URL to fetch
 * @returns Array of feed items
 */
export async function fetchFeed(url: string): Promise<FeedItem[]> {
  return invoke<FeedItem[]>('fetch_feed', { url });
}

/**
 * Get metadata about a feed without fetching all items.
 * @param url - The feed URL to check
 * @returns Feed metadata
 */
export async function getFeedMetadata(url: string): Promise<FeedMetadata> {
  return invoke<FeedMetadata>('get_feed_metadata', { url });
}

// ============================================================================
// Article Operations
// ============================================================================

/**
 * Scrape and extract content from an article URL.
 * @param url - The article URL to scrape
 * @returns Scraped and cleaned content
 */
export async function scrapeArticle(url: string): Promise<ScrapedContent> {
  return invoke<ScrapedContent>('scrape_article', { url });
}

/**
 * Get a stored article by ID.
 * @param id - Article UUID
 * @returns The article if found
 */
export async function getArticle(id: string): Promise<Article | null> {
  return invoke<Article | null>('get_article', { id });
}

/**
 * Get all articles for a subscription.
 * @param subscriptionId - Subscription UUID
 * @returns Array of articles
 */
export async function getArticlesForSubscription(subscriptionId: string): Promise<Article[]> {
  return invoke<Article[]>('get_articles_for_subscription', { subscriptionId });
}

// ============================================================================
// Subscription Operations
// ============================================================================

/**
 * Get all subscriptions.
 * @returns Array of subscriptions
 */
export async function getSubscriptions(): Promise<Subscription[]> {
  return invoke<Subscription[]>('get_subscriptions');
}

/**
 * Add a new subscription.
 * @param feedUrl - URL of the feed
 * @param name - Display name
 * @param sourceType - Type of source (independent, msm, etc.)
 * @returns The created subscription
 */
export async function addSubscription(
  feedUrl: string,
  name: string,
  sourceType: string
): Promise<Subscription> {
  return invoke<Subscription>('add_subscription', { feedUrl, name, sourceType });
}

/**
 * Remove a subscription.
 * @param id - Subscription UUID
 */
export async function removeSubscription(id: string): Promise<void> {
  return invoke<void>('remove_subscription', { id });
}

/**
 * Toggle subscription active state.
 * @param id - Subscription UUID
 * @param isActive - New active state
 */
export async function toggleSubscription(id: string, isActive: boolean): Promise<void> {
  return invoke<void>('toggle_subscription', { id, isActive });
}

// ============================================================================
// Analysis Operations
// ============================================================================

/**
 * De-fluff an article (remove emotional language, detect fallacies).
 * @param articleId - Article UUID to analyze
 * @returns Analysis results (returned inline with article for now)
 */
export async function defluffArticle(articleId: string): Promise<Article> {
  return invoke<Article>('defluff_article', { articleId });
}

/**
 * Refresh all active subscriptions.
 * @returns Number of new articles fetched
 */
export async function refreshAllFeeds(): Promise<number> {
  return invoke<number>('refresh_all_feeds');
}

// ============================================================================
// Error Handling Utilities
// ============================================================================

/**
 * Wrapper to handle Tauri invoke errors consistently.
 */
export async function safeInvoke<T>(
  fn: () => Promise<T>,
  fallback: T
): Promise<{ data: T; error: string | null }> {
  try {
    const data = await fn();
    return { data, error: null };
  } catch (err) {
    const error = err instanceof Error ? err.message : String(err);
    console.error('Tauri invoke error:', error);
    return { data: fallback, error };
  }
}
