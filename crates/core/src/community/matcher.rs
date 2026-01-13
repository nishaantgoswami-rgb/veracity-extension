//! URL matching for Community Notes.
//!
//! This module handles matching article URLs against the Community Notes database.
//! URLs are normalized to handle variations (http vs https, trailing slashes,
//! URL shorteners, query parameters, etc.).

use std::collections::HashMap;
use tracing::debug;
use url::Url;

use super::CommunityNote;

/// Result of matching a URL against Community Notes.
#[derive(Debug, Clone)]
pub struct MatchResult {
    /// The original URL that was matched
    pub original_url: String,

    /// The normalized URL used for matching
    pub normalized_url: String,

    /// Matching notes (may be multiple for same URL)
    pub notes: Vec<CommunityNote>,

    /// Whether an exact match was found
    pub exact_match: bool,
}

impl MatchResult {
    /// Check if any notes were found.
    pub fn has_notes(&self) -> bool {
        !self.notes.is_empty()
    }

    /// Get the best (most helpful) note.
    pub fn best_note(&self) -> Option<&CommunityNote> {
        self.notes
            .iter()
            .filter(|n| n.is_shown())
            .max_by(|a, b| a.helpful_ratio.partial_cmp(&b.helpful_ratio).unwrap())
            .or_else(|| self.notes.first())
    }

    /// Get count of helpful notes.
    pub fn helpful_note_count(&self) -> usize {
        self.notes.iter().filter(|n| n.is_shown()).count()
    }
}

/// Matcher for finding Community Notes by URL.
pub struct NoteMatcher {
    /// Notes indexed by normalized URL
    notes_by_url: HashMap<String, Vec<CommunityNote>>,

    /// Notes indexed by domain (for fuzzy matching)
    notes_by_domain: HashMap<String, Vec<CommunityNote>>,
}

impl NoteMatcher {
    /// Create a new empty matcher.
    pub fn new() -> Self {
        Self {
            notes_by_url: HashMap::new(),
            notes_by_domain: HashMap::new(),
        }
    }

    /// Create a matcher with pre-loaded notes.
    pub fn with_notes(notes: Vec<CommunityNote>) -> Self {
        let mut matcher = Self::new();
        for note in notes {
            matcher.add_note(note);
        }
        matcher
    }

    /// Add a note to the index.
    pub fn add_note(&mut self, note: CommunityNote) {
        let normalized = normalize_url(&note.target_url);

        // Index by full normalized URL
        self.notes_by_url
            .entry(normalized.clone())
            .or_default()
            .push(note.clone());

        // Index by domain for fuzzy matching
        if let Some(domain) = extract_domain(&note.target_url) {
            self.notes_by_domain.entry(domain).or_default().push(note);
        }
    }

    /// Get the number of indexed notes.
    pub fn note_count(&self) -> usize {
        self.notes_by_url.values().map(|v| v.len()).sum()
    }

    /// Find notes matching a URL.
    pub fn find(&self, url: &str) -> MatchResult {
        let normalized = normalize_url(url);

        debug!(original = url, normalized = %normalized, "Searching for community notes");

        // Try exact match first
        if let Some(notes) = self.notes_by_url.get(&normalized) {
            debug!(count = notes.len(), "Found exact match");
            return MatchResult {
                original_url: url.to_string(),
                normalized_url: normalized,
                notes: notes.clone(),
                exact_match: true,
            };
        }

        // Try domain-based fuzzy match
        if let Some(domain) = extract_domain(url) {
            if let Some(domain_notes) = self.notes_by_domain.get(&domain) {
                // Filter to notes that might match this specific article
                let path = extract_path(url);
                let matching: Vec<_> = domain_notes
                    .iter()
                    .filter(|n| {
                        let note_path = extract_path(&n.target_url);
                        paths_similar(&path, &note_path)
                    })
                    .cloned()
                    .collect();

                if !matching.is_empty() {
                    debug!(count = matching.len(), "Found fuzzy match by domain");
                    return MatchResult {
                        original_url: url.to_string(),
                        normalized_url: normalized,
                        notes: matching,
                        exact_match: false,
                    };
                }
            }
        }

        // No match
        MatchResult {
            original_url: url.to_string(),
            normalized_url: normalized,
            notes: vec![],
            exact_match: false,
        }
    }

    /// Check if a URL has any notes.
    pub fn has_notes(&self, url: &str) -> bool {
        let normalized = normalize_url(url);
        self.notes_by_url.contains_key(&normalized)
    }
}

impl Default for NoteMatcher {
    fn default() -> Self {
        Self::new()
    }
}

/// Normalize a URL for matching.
///
/// This handles common variations:
/// - Remove protocol (http vs https)
/// - Remove www. prefix
/// - Remove trailing slashes
/// - Sort query parameters
/// - Remove tracking parameters (utm_*, fbclid, etc.)
pub fn normalize_url(url: &str) -> String {
    // Try to parse as URL
    let parsed = match Url::parse(url) {
        Ok(u) => u,
        Err(_) => {
            // If not a valid URL, just lowercase and return
            return url.to_lowercase().trim_end_matches('/').to_string();
        }
    };

    let mut normalized = String::new();

    // Add domain (without www.)
    if let Some(host) = parsed.host_str() {
        let clean_host = host.strip_prefix("www.").unwrap_or(host).to_lowercase();
        normalized.push_str(&clean_host);
    }

    // Add path (without trailing slash)
    let path = parsed.path().trim_end_matches('/');
    if !path.is_empty() {
        normalized.push_str(path);
    }

    // Add sorted, filtered query parameters
    let tracking_params = [
        "utm_source",
        "utm_medium",
        "utm_campaign",
        "utm_term",
        "utm_content",
        "fbclid",
        "gclid",
        "ref",
        "source",
    ];

    let mut query_pairs: Vec<_> = parsed
        .query_pairs()
        .filter(|(k, _)| !tracking_params.contains(&k.as_ref()))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();

    query_pairs.sort_by(|a, b| a.0.cmp(&b.0));

    if !query_pairs.is_empty() {
        normalized.push('?');
        let params: Vec<_> = query_pairs
            .iter()
            .map(|(k, v)| {
                if v.is_empty() {
                    k.clone()
                } else {
                    format!("{}={}", k, v)
                }
            })
            .collect();
        normalized.push_str(&params.join("&"));
    }

    normalized
}

/// Extract domain from a URL.
fn extract_domain(url: &str) -> Option<String> {
    Url::parse(url).ok().and_then(|u| {
        u.host_str()
            .map(|h| h.strip_prefix("www.").unwrap_or(h).to_lowercase())
    })
}

/// Extract path from a URL.
fn extract_path(url: &str) -> String {
    Url::parse(url)
        .map(|u| u.path().to_lowercase())
        .unwrap_or_default()
}

/// Check if two paths are similar (for fuzzy matching).
fn paths_similar(path1: &str, path2: &str) -> bool {
    if path1 == path2 {
        return true;
    }

    // Check if one path contains the other (handles trailing slashes, etc.)
    let p1 = path1.trim_matches('/');
    let p2 = path2.trim_matches('/');

    if p1 == p2 {
        return true;
    }

    // Check if paths share significant segments
    let segments1: Vec<_> = p1.split('/').filter(|s| !s.is_empty()).collect();
    let segments2: Vec<_> = p2.split('/').filter(|s| !s.is_empty()).collect();

    if segments1.is_empty() || segments2.is_empty() {
        return false;
    }

    // If the last segment (often the article slug) matches, consider it similar
    segments1.last() == segments2.last()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_url_basic() {
        assert_eq!(
            normalize_url("https://www.example.com/article/"),
            "example.com/article"
        );
        assert_eq!(
            normalize_url("http://example.com/article"),
            "example.com/article"
        );
    }

    #[test]
    fn test_normalize_url_tracking_params() {
        let url = "https://example.com/article?utm_source=twitter&id=123";
        assert_eq!(normalize_url(url), "example.com/article?id=123");
    }

    #[test]
    fn test_normalize_url_query_sorting() {
        let url = "https://example.com?b=2&a=1";
        assert_eq!(normalize_url(url), "example.com?a=1&b=2");
    }

    #[test]
    fn test_matcher_exact_match() {
        let mut matcher = NoteMatcher::new();
        let note = CommunityNote::new(
            "note123",
            "https://www.example.com/article",
            "This is misleading",
        );
        matcher.add_note(note);

        let result = matcher.find("https://example.com/article/");
        assert!(result.has_notes());
        assert!(result.exact_match);
        assert_eq!(result.notes.len(), 1);
    }

    #[test]
    fn test_matcher_no_match() {
        let matcher = NoteMatcher::new();
        let result = matcher.find("https://example.com/no-note");
        assert!(!result.has_notes());
    }

    #[test]
    fn test_paths_similar() {
        assert!(paths_similar("/article/slug", "/article/slug/"));
        assert!(paths_similar("/article/slug", "/article/slug"));
        assert!(paths_similar("/2024/01/slug", "/news/2024/01/slug")); // Same slug
        assert!(!paths_similar("/article/one", "/article/two"));
    }
}
