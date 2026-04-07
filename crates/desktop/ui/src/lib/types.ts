// TypeScript types matching Rust types from veracity-core.
// Keep in sync with crates/core/src/[module]/types.rs

// ============================================================================
// Ingestion Types (crates/core/src/ingestion/types.rs)
// ============================================================================

/** A single item from an RSS/Atom feed */
export interface FeedItem {
  /** Unique identifier (from feed or generated) */
  id: string;
  /** Article title */
  title: string;
  /** URL to the full article */
  link: string;
  /** Publication date (ISO 8601) */
  published: string | null;
  /** Brief summary or description from feed */
  summary: string | null;
  /** Author name(s) */
  authors: string[];
  /** Categories/tags from feed */
  categories: string[];
  /** Source feed URL */
  source_feed: string;
  /** Image/thumbnail URL */
  image_url: string | null;
}

/** Metadata about a feed source */
export interface FeedMetadata {
  /** Unique identifier for this feed */
  id: string;
  /** The feed URL */
  url: string;
  /** Human-readable title of the feed */
  title: string;
  /** Optional description */
  description: string | null;
  /** Last time this feed was fetched (ISO 8601) */
  last_fetched: string | null;
}

/** Extracted content from a scraped web page */
export interface ScrapedContent {
  /** Original URL */
  url: string;
  /** Extracted title */
  title: string;
  /** Main article text (cleaned of boilerplate) */
  text: string;
  /** HTML content (if preserved) */
  html: string | null;
  /** Byline/author if detected */
  byline: string | null;
  /** Detected publication date (ISO 8601) */
  published: string | null;
  /** Excerpt/lead paragraph */
  excerpt: string | null;
  /** URLs found within the content (for provenance tracking) */
  links: string[];
  /** Time when content was scraped (ISO 8601) */
  scraped_at: string;
  /** Word count of extracted text */
  word_count: number;
}

// ============================================================================
// Storage Types (crates/core/src/storage/types.rs)
// ============================================================================

/** A stored article with analysis results */
export interface Article {
  /** Unique identifier (UUID) */
  id: string;
  /** Original URL */
  url: string;
  /** Article title */
  title: string;
  /** Cleaned article text (after de-fluffing) */
  text: string;
  /** Original raw text */
  raw_text: string | null;
  /** Author/byline */
  author: string | null;
  /** Publication date (ISO 8601) */
  published_at: string | null;
  /** When this article was fetched (ISO 8601) */
  fetched_at: string;
  /** Emotional score from de-fluffing (0.0 to 1.0) */
  emotional_score: number;
  /** Overall provenance score (0-100) */
  provenance_score: number;
  /** Source feed URL (if from RSS) */
  source_feed: string | null;
}

/** A stored claim extracted from an article */
export interface Claim {
  /** Unique identifier (UUID) */
  id: string;
  /** Subject of the claim (e.g., "Senator Smith") */
  subject: string;
  /** Predicate/action (e.g., "introduced") */
  predicate: string;
  /** Object of the claim (e.g., "Bill 2024-456") */
  object: string;
  /** Date the claim refers to (ISO 8601) */
  claim_date: string | null;
  /** URL to primary source (if found) */
  primary_source_url: string | null;
  /** Whether this is hearsay */
  is_hearsay: boolean;
  /** Confidence level */
  confidence: FactConfidence;
  /** Associated article ID (UUID) */
  article_id: string;
  /** Associated Community Note ID (if any) */
  community_note_id: string | null;
  /** When this claim was extracted (ISO 8601) */
  created_at: string;
}

/** How we fetch content from a subscription */
export type SubscriptionFetchType = 'rss' | 'web_scrape';

/** A feed subscription */
export interface Subscription {
  /** Unique identifier (UUID) */
  id: string;
  /** Feed URL (or website URL for web scraping) */
  feed_url: string;
  /** Display name */
  name: string;
  /** How we fetch content: "rss" or "web_scrape" */
  subscription_type: SubscriptionFetchType;
  /** Source type (e.g., "independent", "msm", "substack") */
  source_type: SourceType;
  /** Associated journalist name (if applicable) */
  journalist_name: string | null;
  /** Topic tags */
  tags: string[];
  /** Whether this subscription is active */
  is_active: boolean;
  /** Last successful fetch time (ISO 8601) */
  last_fetched: string | null;
  /** When this subscription was created (ISO 8601) */
  created_at: string;
}

/** A followed topic */
export interface Topic {
  /** Unique identifier (UUID) */
  id: string;
  /** Display name (e.g., "India AI") */
  name: string;
  /** Search query used to find articles */
  query: string;
  /** Optional description */
  description: string | null;
  /** Optional icon/emoji */
  icon: string | null;
  /** Whether this topic is active */
  is_active: boolean;
  /** Last time this topic was refreshed (ISO 8601) */
  last_refreshed: string | null;
  /** When this topic was created (ISO 8601) */
  created_at: string;
}

// ============================================================================
// Analysis Types (crates/core/src/analysis/types.rs)
// ============================================================================

/** Result of de-fluffing an article */
export interface DefluffedContent {
  /** Original text that was analyzed */
  original: string;
  /** Cleaned text with emotional language removed */
  cleaned: string;
  /** List of removed/flagged phrases */
  removed_phrases: RemovedPhrase[];
  /** Detected logical fallacies */
  fallacies: DetectedFallacy[];
  /** Overall emotional intensity score (0.0 = neutral, 1.0 = highly emotional) */
  emotional_score: number;
}

/** Source classification from deterministic extraction */
export interface SourceClassification {
  category: string;
  confidence: number;
}

/** Weak signal detected in article */
export interface WeakSignal {
  signal_type: string;
  text: string;
  context: string;
  severity: number;
}

/** Result of deterministic article extraction */
export interface ExtractedArticle {
  canonical_url: string;
  original_url: string;
  title: string;
  byline: string | null;
  publish_date: string | null;
  cleaned_text: string;
  source_classification: SourceClassification;
  source_confidence: number;
  weak_signals: WeakSignal[];
  weak_signals_score: number;
  html: string | null;
  links: string[];
  word_count: number;
  is_substantive: boolean;
  is_aggregator: boolean;
}

/** Combined result of article extraction and LLM analysis */
export interface ArticleAnalysisResult {
  extracted: ExtractedArticle | null;
  llm_analysis: DefluffedContent | null;
  extraction_error: string | null;
  llm_available: boolean;
}

/** A phrase that was removed or flagged during de-fluffing */
export interface RemovedPhrase {
  /** The original phrase */
  phrase: string;
  /** Why it was flagged */
  reason: string;
  /** Category of the phrase */
  category: PhraseCategory;
  /** Position in original text (character offset) */
  position: number;
}

/** Categories of flagged phrases */
export type PhraseCategory =
  | 'EmotionalAdjective'
  | 'LoadedAdverb'
  | 'WeaselWord'
  | 'AppealToEmotion'
  | 'UnattributedClaim';

/** A detected logical fallacy in the text */
export interface DetectedFallacy {
  /** Type of fallacy */
  fallacy_type: FallacyType;
  /** The text segment containing the fallacy */
  text: string;
  /** Explanation of why this is a fallacy */
  explanation: string;
  /** Confidence in the detection (0.0 to 1.0) */
  confidence: number;
}

/** Types of logical fallacies that can be detected */
export type FallacyType =
  | 'AdHominem'
  | 'StrawMan'
  | 'AppealToAuthority'
  | 'BeggingTheQuestion'
  | 'FalseDichotomy'
  | 'FalseCause'
  | 'Bandwagon'
  | 'WeakAnalogy'
  | 'AppealToEmotion'
  | 'CircularReasoning';

/** Confidence level for extracted facts */
export type FactConfidence = 'VeryHigh' | 'High' | 'Medium' | 'Low';

/** Get numeric score for confidence level */
export function getConfidenceScore(confidence: FactConfidence): number {
  switch (confidence) {
    case 'VeryHigh':
      return 100;
    case 'High':
      return 80;
    case 'Medium':
      return 50;
    case 'Low':
      return 10;
  }
}

/** An extracted factual assertion (subject-verb-object) */
export interface ExtractedFact {
  /** The subject of the assertion */
  subject: string;
  /** The predicate/action */
  predicate: string;
  /** The object */
  object: string;
  /** Original sentence this was extracted from */
  source_sentence: string;
  /** Confidence level in this extraction */
  confidence: FactConfidence;
  /** Hearsay indicators found */
  hearsay_indicators: HearsayIndicator[];
  /** Whether this fact is considered hearsay (unverified) */
  is_hearsay: boolean;
}

/** Indicators of hearsay/unverified claims */
export interface HearsayIndicator {
  /** The indicator phrase (e.g., "sources say") */
  phrase: string;
  /** Type of hearsay indicator */
  indicator_type: HearsayType;
}

/** Types of hearsay indicators */
export type HearsayType =
  | 'AnonymousSource'
  | 'Reportedly'
  | 'WeaselPhrase'
  | 'UnnamedOfficial'
  | 'PassiveVoiceHedge';

// ============================================================================
// UI-Specific Types
// ============================================================================

/** Source type classification */
export type SourceType = 'independent' | 'msm' | 'substack' | 'government' | 'other';

/** Get display label for source type */
export function getSourceTypeLabel(type: SourceType): string {
  switch (type) {
    case 'independent':
      return 'Independent';
    case 'msm':
      return 'Mainstream Media';
    case 'substack':
      return 'Substack';
    case 'government':
      return 'Government';
    case 'other':
      return 'Other';
  }
}

/** Get provenance score color class */
export function getProvenanceColor(score: number): string {
  if (score >= 80) return 'provenance-high';
  if (score >= 50) return 'provenance-medium';
  return 'provenance-low';
}

/** View state for the application — canonical product spine */
export type ViewState = 'feed' | 'research' | 'library' | 'workspace_detail' | 'monitor' | 'settings';

/** Application state */
export interface AppState {
  /** Currently selected subscription ID */
  selectedSubscription: string | null;
  /** Currently selected article */
  selectedArticle: Article | null;
  /** Current view */
  currentView: ViewState;
  /** Loading state */
  isLoading: boolean;
  /** Error message if any */
  error: string | null;
}

// ============================================================================
// Feed Discovery Types
// ============================================================================

/** Category of news source */
export type FeedCategory =
  | 'wire_service'
  | 'mainstream'
  | 'independent'
  | 'technology'
  | 'business'
  | 'science'
  | 'politics'
  | 'world'
  | 'newsletter'
  | 'government'
  | 'fact_check';

/** Category info from backend */
export interface CategoryInfo {
  id: string;
  name: string;
}

/** A curated feed entry from the catalog */
export interface CatalogEntry {
  /** Unique identifier */
  id: string;
  /** Display name of the source */
  name: string;
  /** RSS/Atom feed URL */
  feed_url: string;
  /** Website URL */
  website_url: string;
  /** Short description */
  description: string;
  /** Primary category */
  category: FeedCategory;
  /** Additional tags */
  tags: string[];
  /** Country/region */
  region: string | null;
  /** Language code */
  language: string;
  /** Icon URL */
  icon_url: string | null;
  /** Is featured/popular */
  featured: boolean;
}

/** Discovered feed from auto-discovery */
export interface DiscoveredFeed {
  url: string;
  title: string | null;
  feed_type: string;
}

/** Web search result */
export interface WebSearchResult {
  title: string;
  url: string;
  description: string;
}

/** A discovered source from web search */
export interface DiscoveredSource {
  title: string;
  url: string;
  description: string;
  /** Category of the source (official, news, blog, community, other) */
  category: string;
  /** RSS/Atom feeds found on this site (null = no RSS, use web scraping) */
  feeds: DiscoveredFeed[] | null;
  /** Whether this source can be subscribed via web scraping */
  supports_web_scrape: boolean;
}

/** Categorized web search results */
export interface CategorizedWebResults {
  /** Official sources (company sites, documentation) */
  official: DiscoveredSource[];
  /** News publications */
  news: DiscoveredSource[];
  /** Blogs and personal sites */
  blogs: DiscoveredSource[];
  /** Community sites (forums, Reddit, etc.) */
  community: DiscoveredSource[];
  /** Other/uncategorized */
  other: DiscoveredSource[];
}

/** Combined source discovery result */
export interface SourceDiscoveryResult {
  /** Results from the curated catalog */
  catalog_results: CatalogEntry[];
  /** Results from web search, categorized by source type */
  web_results: CategorizedWebResults;
}

// ============================================================================
// Ollama Status Types
// ============================================================================

/** Ollama LLM status information */
export interface OllamaStatus {
  /** Whether Ollama is running and reachable */
  available: boolean;
  /** List of available models */
  models: string[];
  /** The default model we want to use */
  default_model: string;
  /** Whether the default model is installed */
  has_default_model: boolean;
}

// ============================================================================
// Provenance Types (crates/core/src/provenance/)
// ============================================================================

/** Evidence chain showing path from article to primary sources */
export interface EvidenceChainInfo {
  /** Unique identifier */
  id: string;
  /** The claim being traced */
  claim: string;
  /** Nodes in the chain */
  nodes: EvidenceNodeInfo[];
  /** Overall credibility score (0-100) */
  credibility_score: number;
  /** Whether a primary source was found */
  has_primary_source: boolean;
  /** Maximum depth traversed */
  max_depth: number;
  /** Summary for display */
  summary: ChainSummaryInfo;
}

/** A node in the evidence chain representing a source */
export interface EvidenceNodeInfo {
  /** Unique identifier */
  id: string;
  /** URL of this source */
  url: string;
  /** Title or description */
  title: string;
  /** Source rank (Primary, Secondary, Tertiary, Hearsay) */
  rank: SourceRank;
  /** Credibility score for this rank (0-100) */
  rank_score: number;
  /** Artifact type (GovernmentRecord, CourtDocument, etc.) */
  artifact_type: string;
  /** Depth in the chain (0 = root article) */
  depth: number;
}

/** Summary of an evidence chain for quick display */
export interface ChainSummaryInfo {
  /** The claim being traced */
  claim: string;
  /** Total number of sources found */
  total_sources: number;
  /** Number of primary sources */
  primary_sources: number;
  /** Maximum depth traversed */
  max_depth: number;
  /** Overall credibility score */
  credibility_score: number;
  /** Whether verified (has primary source) */
  is_verified: boolean;
}

/** Source rank classification */
export type SourceRank = 'Primary' | 'Secondary' | 'Tertiary' | 'Hearsay';

/** Get display label for source rank */
export function getSourceRankLabel(rank: SourceRank): string {
  switch (rank) {
    case 'Primary':
      return 'Primary Source';
    case 'Secondary':
      return 'Secondary Source';
    case 'Tertiary':
      return 'Tertiary Source';
    case 'Hearsay':
      return 'Hearsay/Unverified';
  }
}

/** Get color class for source rank */
export function getSourceRankColor(rank: SourceRank): string {
  switch (rank) {
    case 'Primary':
      return 'rank-primary';
    case 'Secondary':
      return 'rank-secondary';
    case 'Tertiary':
      return 'rank-tertiary';
    case 'Hearsay':
      return 'rank-hearsay';
  }
}

// ============================================================================
// Community Notes Types
// ============================================================================

/** A Community Note from X (Twitter) */
export interface CommunityNoteInfo {
  /** Note ID */
  note_id: string;
  /** Target URL this note is attached to */
  target_url: string;
  /** Full note text */
  note_text: string;
  /** Status (e.g., "Rated Helpful") */
  status: string;
  /** Whether the note is currently shown */
  is_shown: boolean;
  /** Number of helpful ratings */
  helpful_count: number;
  /** Number of not helpful ratings */
  not_helpful_count: number;
  /** Helpful percentage (0-100) */
  helpful_percentage: number;
  /** Display summary (shortened version) */
  summary: string;
  /** Helpfulness display string */
  helpfulness_display: string;
}

/** Result of matching a URL against Community Notes */
export interface CommunityNoteMatchInfo {
  /** Original URL searched */
  original_url: string;
  /** Normalized URL used for matching */
  normalized_url: string;
  /** Whether any notes were found */
  has_notes: boolean;
  /** Whether it was an exact match */
  exact_match: boolean;
  /** Number of notes found */
  note_count: number;
  /** The notes found */
  notes: CommunityNoteInfo[];
  /** The best (most helpful) note, if any */
  best_note: CommunityNoteInfo | null;
}

// ============================================================================
// Narrative Clustering Types
// ============================================================================

/** A cluster of articles representing a narrative theme */
export interface NarrativeClusterInfo {
  /** Cluster ID */
  id: number;
  /** Human-readable label for the narrative */
  label: string;
  /** Optional longer description */
  description: string | null;
  /** Number of articles in this cluster */
  article_count: number;
  /** Article IDs in this cluster */
  article_ids: string[];
  /** Representative article titles */
  representative_titles: string[];
  /** Percentage of total articles (0-100) */
  percentage: number;
}

/** Result of clustering articles */
export interface ClusterResultInfo {
  /** The narrative clusters */
  clusters: NarrativeClusterInfo[];
  /** Total number of articles clustered */
  total_articles: number;
  /** Number of clusters */
  num_clusters: number;
}

/** Get a color for a cluster based on its index */
export function getClusterColor(index: number): string {
  const colors = [
    '#3b82f6', // blue
    '#10b981', // emerald
    '#f59e0b', // amber
    '#ef4444', // red
    '#8b5cf6', // violet
    '#ec4899', // pink
    '#06b6d4', // cyan
    '#84cc16', // lime
    '#f97316', // orange
    '#6366f1', // indigo
  ];
  return colors[index % colors.length];
}

// ============================================================================
// Research Engine Types
// ============================================================================

/** Research mode types */
export type ResearchMode = 'research' | 'deep' | 'defluff' | 'primary' | 'compare' | 'corpus';

/** Get display label for research mode */
export function getResearchModeLabel(mode: ResearchMode): string {
  switch (mode) {
    case 'research':
      return 'Research';
    case 'deep':
      return 'Deep Research';
    case 'defluff':
      return 'De-Fluff';
    case 'primary':
      return 'Primary Source';
    case 'compare':
      return 'Compare Narratives';
    case 'corpus':
      return 'Corpus';
  }
}

/** Get description for research mode */
export function getResearchModeDescription(mode: ResearchMode): string {
  switch (mode) {
    case 'research':
      return 'Standard sourced answers for broad questions';
    case 'deep':
      return 'Recursive retrieval, tracing, and synthesis';
    case 'defluff':
      return 'Extract factual assertions from noisy content';
    case 'primary':
      return 'Prioritize origin documents and strongest evidence';
    case 'compare':
      return 'Inspect differing frames and missing support';
    case 'corpus':
      return 'Combine web research with uploads and saved sources';
  }
}

/** A research session (conversation thread) */
export interface ResearchSession {
  /** Unique identifier */
  id: string;
  /** Session title (first question or user-defined) */
  title: string;
  /** Research mode used */
  mode: ResearchMode;
  /** When the session was created */
  created_at: string;
  /** Last activity time */
  updated_at: string;
  /** Number of messages in this session */
  message_count: number;
}

/** A message in a research session */
export interface ResearchMessage {
  /** Unique identifier */
  id: string;
  /** Whether this is a user message or assistant */
  role: 'user' | 'assistant';
  /** Message content */
  content: string;
  /** Sources/citations used (for assistant messages) */
  sources: ResearchSource[];
  /** Timestamp */
  created_at: string;
  /** Whether the message is being streamed */
  isStreaming?: boolean;
}

/** A source cited in research output */
export interface ResearchSource {
  /** Source URL */
  url: string;
  /** Source title */
  title: string;
  /** Relevance score (0-100) */
  relevance_score: number;
  /** Source type */
  source_type: SourceType;
  /** Whether this is a primary source */
  is_primary: boolean;
}

/** A saved research workspace */
export interface Workspace {
  /** Unique identifier */
  id: string;
  /** Workspace name */
  name: string;
  /** Optional description */
  description: string | null;
  /** Topics covered */
  topics: string[];
  /** Number of sessions */
  session_count: number;
  /** Workspace template type */
  template: string | null;
  /** Workspace type (e.g., "research") - canonical Block 2 field per ADR-0019 */
  workspace_type: string;
  /** Status ("active", "archived", etc.) */
  status: string;
  /** Whether monitoring is active */
  monitoring_enabled: boolean;
  /** Engine status (per ADR-0020) */
  engine_status: string | null;
  /** When last reviewed (per ADR-0020) */
  last_reviewed_at: string | null;
  /** When created */
  created_at: string;
  /** Last modified */
  updated_at: string;
}

/** Summary section for workspace detail response (canonical Block 2 shape) */
export interface WorkspaceDetailSummary {
  /** Optional overview text summarizing the workspace purpose */
  overview: string | null;
  /** Key focus areas/topics for this investigation */
  focus_areas: string[];
  /** Tags associated with the workspace */
  tags: string[];
}

/** Analysis section for workspace detail response */
export interface WorkspaceDetailAnalysis {
  /** Primary claim or thesis being investigated */
  primary_claim: string | null;
  /** Key findings extracted from sources */
  key_findings: string[];
  /** Confidence level assessment: "low", "medium", or "high" */
  confidence_level: string | null;
}

/** Evidence item in workspace detail response */
export interface WorkspaceDetailEvidence {
  /** Unique identifier for this evidence */
  id: string;
  /** The claim text if available */
  claim: string | null;
  /** Credibility score (0-100) if assessed */
  credibility_score: number | null;
  /** Whether this evidence has a primary source */
  has_primary_source: boolean;
}

/** Canonical workspace detail response (Block 2 shape) */
export interface WorkspaceDetail extends Workspace {
  /** Summary section with overview and focus areas */
  summary: WorkspaceDetailSummary;
  /** Analysis section with primary claim and findings */
  analysis: WorkspaceDetailAnalysis;
  /** Sources attached to this workspace */
  sources: WorkspaceSourceInfo[];
  /** Evidence/claims associated with this workspace */
  evidence: WorkspaceDetailEvidence[];
  /** Count of articles associated with this workspace */
  article_count: number;
}

/** Source attached to a workspace */
export interface WorkspaceSourceInfo {
  id: string;
  workspace_id: string;
  url: string;
  title: string | null;
  source_type: string | null;
  added_at: string;
}

/** Note/annotation on a workspace */
export interface WorkspaceNoteInfo {
  id: string;
  workspace_id: string;
  content: string;
  note_type: string | null;
  created_at: string;
  updated_at: string;
}

// ============================================================================
// Workspace Promotion Types (Canonical Block 2 Contract)
// ============================================================================

/** Origin information for workspace promotion (per promotion-api-contract.md) */
export interface PromotionOrigin {
  /** Kind of source (e.g., "workbench") */
  kind: string;
  /** Session identifier */
  session_id: string;
  /** Inquiry identifier */
  inquiry_id: string;
  /** Source of promotion */
  source: string;
}

/** Seeded note during workspace promotion */
export interface SeededNote {
  content: string;
}

/** Seeded source during workspace promotion */
export interface SeededSource {
  url: string;
  title?: string | null;
}

/** Seeded artifact during workspace promotion */
export interface SeededArtifact {
  artifact_type: string;
  label: string;
  payload: Record<string, unknown>;
}

/** Seed data for workspace promotion */
export interface PromotionSeed {
  query?: string | null;
  summary_seed?: string | null;
  notes?: SeededNote[];
  sources?: SeededSource[];
  artifacts?: SeededArtifact[];
}

/** Engine configuration for workspace promotion */
export interface EngineConfig {
  auto_start: boolean;
  initial_kg?: unknown | null;
  initial_model?: string | null;
}

/** Monitoring configuration for workspace promotion */
export interface MonitoringConfig {
  enabled: boolean;
}

/** Request payload for workspace promotion (canonical Block 2 contract) */
export interface PromoteWorkspaceRequest {
  workspace_type: string;
  template?: string | null;
  title: string;
  description?: string | null;
  origin: PromotionOrigin;
  seed?: PromotionSeed | null;
  monitoring: MonitoringConfig;
  engine: EngineConfig;
}

/** Result of workspace promotion */
export interface PromotionResult {
  seeded_sources: number;
  seeded_artifacts: number;
  seeded_notes: number;
  engine_started: boolean;
}

/** Detail section for promotion response (per contract) */
export interface PromoteWorkspaceDetail {
  summary?: {
    overview?: string | null;
    focus_areas: string[];
  } | null;
  analysis?: {
    primary_claim?: string | null;
    key_findings: string[];
    confidence_level?: string | null;
  } | null;
  sources: WorkspaceSourceInfo[];
  evidence: unknown[];
}

/** Response for workspace promotion endpoint */
export interface PromoteWorkspaceResponse {
  workspace: Workspace;
  detail: PromoteWorkspaceDetail;
  promotion_result: PromotionResult;
}

/** A monitor update detected for a workspace source */
export interface MonitorUpdate {
  id: string;
  workspace_id: string;
  source_url: string;
  title: string | null;
  summary: string | null;
  detected_at: string;
  acknowledged: boolean;
}

// ============================================================================
// API Types (for transport layer)
// ============================================================================

/** Input for saving an article */
export interface SaveArticleInput {
  url: string;
  title: string;
  text: string;
  rawText?: string | null;
  author?: string | null;
  publishedAt?: string | null;
  emotionalScore: number;
  provenanceScore: number;
  sourceFeed?: string | null;
}

/** SearXNG connection status */
export interface SearxngStatus {
  available: boolean;
  url: string;
  message: string;
}

/** LLM settings response */
export interface LlmSettings {
  provider: string;
  endpoint: string;
  has_api_key: boolean;
  api_key: string | null;
  model: string;
}

/** LLM connection test result */
export interface LlmConnectionStatus {
  available: boolean;
  models: string[];
  message: string;
}

/** Input for research query */
export interface ResearchQueryInput {
  query: string;
  mode: ResearchMode;
}

/** Corpus source from user's personal articles */
export interface CorpusSource {
  url: string;
  title: string;
  source_type: string;
  relevance_score: number;
  provenance_score: number;
  corpus_type: string;
  summary?: string;
  fetched_at?: string;
}

/** Gap analysis between corpus and web sources */
export interface GapAnalysis {
  has_corpus_coverage: boolean;
  web_only_topics: string[];
  corpus_only_topics: string[];
  recommendation: string;
}

/** Result from a research query */
export interface ResearchResult {
  answer: string;
  sources: ResearchSource[];
  mode: string;
  processing_time_ms: number;
  corpus_sources?: CorpusSource[];
  gap_analysis?: GapAnalysis;
}

// ============================================================================
// Investigation Engine types (ADR-0014)
// ============================================================================

export type {
  InvestigationDepth,
  ClaimStatus,
  InvestigationPhase,
  InvestigationSourceType,
  InvestigationClaim,
  InvestigationSource,
  NarrativeFrame,
  TimelineEvent,
  InvestigationResult,
  InvestigateRequest,
} from './types/investigation';
