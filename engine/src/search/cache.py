"""TTL-based search result cache to reduce duplicate queries and API costs.

The cache is keyed on (query_normalized, max_results) where query_normalized
is the query lowercased and stripped of leading/trailing whitespace.

Features:
- TTL-based expiry (configurable via VERACITY_SEARCH_CACHE_TTL_SECONDS)
- LRU eviction when max size is reached
- Thread-safe for async use
"""

from __future__ import annotations

import logging
import time
from collections import OrderedDict
from dataclasses import dataclass
from typing import TYPE_CHECKING

from ..config import settings
from .types import SearchResults

if TYPE_CHECKING:
    pass

logger = logging.getLogger(__name__)

# Default TTL in seconds (5 minutes)
DEFAULT_TTL_SECONDS = 300

# Maximum number of cache entries
MAX_CACHE_SIZE = 1000


@dataclass
class CacheEntry:
    """A cache entry with results and expiry timestamp."""

    results: SearchResults
    expiry: float  # Unix timestamp when this entry expires


class SearchCache:
    """In-memory TTL cache for search results.

    Uses an OrderedDict for LRU eviction: entries are moved to the end
    when accessed, and the oldest entry is evicted when the cache is full.

    Thread-safety: Python's GIL protects simple dict operations in async code.
    For production multi-threaded scenarios, consider adding async locks.
    """

    def __init__(
        self,
        ttl_seconds: int | None = None,
        max_size: int | None = None,
    ) -> None:
        """Initialize the search cache.

        Args:
            ttl_seconds: Time-to-live for cache entries in seconds.
                         Defaults to settings.search_cache_ttl_seconds or 300.
            max_size: Maximum number of entries before LRU eviction.
                      Defaults to 1000.
        """
        if ttl_seconds is None:
            ttl_seconds = getattr(settings, "search_cache_ttl_seconds", DEFAULT_TTL_SECONDS)
        if max_size is None:
            max_size = MAX_CACHE_SIZE

        self._ttl = ttl_seconds
        self._max_size = max_size
        self._cache: OrderedDict[str, CacheEntry] = OrderedDict()

    @property
    def ttl_seconds(self) -> int:
        """Return the TTL in seconds."""
        return self._ttl

    @property
    def max_size(self) -> int:
        """Return the maximum cache size."""
        return self._max_size

    @property
    def size(self) -> int:
        """Return the current number of entries in the cache."""
        return len(self._cache)

    def _normalize_query(self, query: str, max_results: int) -> str:
        """Generate a normalized cache key from query and max_results.

        Args:
            query: The search query string.
            max_results: The max_results parameter.

        Returns:
            A normalized cache key string.
        """
        normalized = query.lower().strip()
        return f"{normalized}|{max_results}"

    def get(self, query: str, max_results: int) -> SearchResults | None:
        """Get cached search results if available and not expired.

        Args:
            query: The search query string.
            max_results: The max_results parameter.

        Returns:
            SearchResults if cache hit and not expired, None otherwise.
        """
        key = self._normalize_query(query, max_results)

        if key not in self._cache:
            logger.debug("Cache miss for query: %s (max_results=%d)", query, max_results)
            return None

        entry = self._cache[key]
        now = time.monotonic()

        if now >= entry.expiry:
            # Entry has expired
            del self._cache[key]
            logger.debug("Cache expired for query: %s (max_results=%d)", query, max_results)
            return None

        # Move to end (most recently used)
        self._cache.move_to_end(key)

        logger.debug(
            "Cache hit for query: %s (max_results=%d), results=%d",
            query,
            max_results,
            len(entry.results.results),
        )
        return entry.results

    def set(self, query: str, max_results: int, results: SearchResults) -> None:
        """Cache search results with TTL.

        Args:
            query: The search query string.
            max_results: The max_results parameter.
            results: The search results to cache.
        """
        key = self._normalize_query(query, max_results)
        now = time.monotonic()
        expiry = now + self._ttl

        # If key exists, remove it first (will be re-added at end)
        if key in self._cache:
            del self._cache[key]

        # Evict oldest entry if at capacity
        while len(self._cache) >= self._max_size:
            oldest_key = next(iter(self._cache))
            del self._cache[oldest_key]
            logger.debug("Cache evicted oldest entry (LRU): %s", oldest_key)

        # Add new entry
        self._cache[key] = CacheEntry(results=results, expiry=expiry)
        logger.debug(
            "Cached results for query: %s (max_results=%d), ttl=%ds, size=%d/%d",
            query,
            max_results,
            self._ttl,
            len(self._cache),
            self._max_size,
        )

    def clear(self) -> int:
        """Clear all cache entries.

        Returns:
            Number of entries cleared.
        """
        count = len(self._cache)
        self._cache.clear()
        logger.debug("Cache cleared, removed %d entries", count)
        return count

    def cleanup_expired(self) -> int:
        """Remove all expired entries from the cache.

        Returns:
            Number of expired entries removed.
        """
        now = time.monotonic()
        expired_keys = [
            key for key, entry in self._cache.items() if now >= entry.expiry
        ]

        for key in expired_keys:
            del self._cache[key]

        if expired_keys:
            logger.debug("Cache cleanup removed %d expired entries", len(expired_keys))

        return len(expired_keys)


# Module-level singleton cache instance
_cache: SearchCache | None = None


def get_cache() -> SearchCache:
    """Get the module-level search cache singleton.

    The cache is created lazily on first call.

    Returns:
        The configured SearchCache instance.
    """
    global _cache
    if _cache is None:
        _cache = SearchCache()
    return _cache


def reset_cache() -> None:
    """Reset the module-level cache singleton.

    Useful for testing or when configuration changes.
    """
    global _cache
    _cache = None
