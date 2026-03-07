# Business Requirements Document: Veracity

## AI-Powered Evidence-First Research Engine

**Version:** 1.1  
**Date:** March 7, 2026  
**Status:** Active Development  
**Platform:** Linux Desktop (CachyOS/Arch) → Web → Mobile (iOS/Android)  
**Technology Stack:** Tauri v2 + Rust + SQLite + Local LLMs (Qwen, Llama)

---

## 1. Executive Summary

**Veracity** is a decentralized, evidence-first research engine designed to help users cut through noise, identify primary sources, compare competing interpretations, and build grounded understanding on any topic. Unlike generic AI search products that stop at retrieval and summarization, Veracity operates on **Evidence-Based Truth Seeking**-grounding claims in primary artifacts (documents, videos, court filings, scientific papers, technical docs, and direct statements) while flagging hearsay, rhetorical framing, and unsupported assertions.

### Key Differentiator

Users receive not just _"a summary"_ but _"evidence, provenance, and explanation"_. The app is a **Private Intelligence Engine** for serious research, not just a news feed or chat wrapper.

**Target User:** Truth-seekers, independent researchers, journalists, analysts, students, founders, operators, academic researchers, and any user doing high-stakes research in noisy information environments.

---

## 2. Problem Statement

### The Trust Crisis

- **Mainstream Media Credibility:** Trust in traditional news organizations has collapsed globally. Users no longer accept claims at face value, even from "authority."
- **Information Asymmetry:** Newsrooms bury stories through omission. The real news is what _isn't_ being reported.
- **Narrative Manipulation:** Emotional language, logical fallacies, and spin obscure facts. A story about a policy becomes an "attack on freedom."
- **Hearsay as News:** "Anonymous sources say..." dominates news. No verifiable primary source. No accountability.
- **Single-Source Reporting:** Journalists cite one government official or corporate press release, then 50 outlets republish it verbatim, creating an illusion of consensus.
- **Lack of Transparency:** Users cannot trace where a claim originated or access the primary evidence.

### Current Market Gaps

1. **Feedly** - Aggregates feeds but offers no fact-checking or narrative analysis.
2. **Ground News** - Compares bias perspectives but relies on mainstream sources; closed-source; Web-only.
3. **Google Fact Check Tools** - Depends on institutional fact-checkers (many discredited); doesn't find primary sources.
4. **Traditional Fact-Checkers** - FactCheck.org, Snopes-themselves viewed as biased by their critics.
5. **AI Search Products** - Fast and convenient, but often flatten source quality, preserve fluff, and hide how conclusions were formed.

**Veracity's Advantage:** Decentralized, transparent, open-source logic, local-first processing (no data mining), and direct evidence linking.

---

## 3. Vision & Mission

### Mission

To restore epistemic integrity in research by helping users gather, clean, trace, compare, and synthesize information with visible evidence quality.

### Vision

A future where no individual is dependent on a corporation, platform, or institution to tell them what is true. Every important claim is traceable to evidence. Every narrative is inspectable. Every summary can be audited.

### Strategic Product Framing

News remains an important entry wedge for Veracity because source tracing, narrative comparison, and provenance scoring are highly visible there.

However, the platform should be architected as general research infrastructure from the start.

Core product capabilities must generalize across:

- current events,
- law and policy,
- technical research,
- academic topics,
- company and vendor diligence,
- health and science,
- markets,
- and any domain where the web contains noise, repetition, spin, or weak sourcing.

### Product Promise

Veracity helps users move from:

- search results to understanding,
- pages to evidence,
- claims to provenance,
- noise to signal,
- and summaries to grounded knowledge.

---

## 4. Core Features (MVP Phase 1)

### 4.0 Research Engine Modes

The MVP should present these capabilities as research modes rather than isolated tools:

- `Research` - sourced answer generation for broad questions
- `Deep Research` - recursive retrieval, tracing, and synthesis
- `De-Fluff` - extract factual assertions from noisy content
- `Primary Source` - prioritize source origin and evidence strength
- `Compare Narratives` - inspect differing frames and missing support
- `Corpus` - combine web research with user uploads and saved sources

### 4.1 Primary Source Hunter Agent

**Objective:** Automatically trace claims back to their origin point across any relevant source type.

#### Functional Requirements

- **Recursive Link Following:** User adds a URL, document, or research target. Engine reads the source, extracts references and hyperlinks, then follows them recursively until it hits:
  - PDF documents
  - `.gov` / `.edu` domains
  - Court filings (PACER, state registries)
  - Video files (with metadata extraction)
  - Scientific papers (arxiv, PubMed)
  - Government press releases
- **Artifact Detection:** Classify content as Primary (Evidence), Secondary (News), or Tertiary (Commentary).
- **Hearsay Flagging:** If article contains phrases like "Anonymous sources," "Reportedly," "Sources familiar with the matter," flag as **UNVERIFIED**.
- **Evidence Chain Display:** Show user the path from summary or commentary to the strongest available evidence.

#### Technical Specification

- **Backend Crate:** `feed-rs`, `reqwest`, `scraper`
- **Storage:** SQLite table `evidence_chain` (source_url, claimed_fact, primary_source_url, artifact_type)
- **Performance Target:** Trace chain within 10 seconds for an average source document.

---

### 4.2 Narrative Separation (De-Fluffing) Engine

**Objective:** Strip emotional language and logical fallacies; return only factual assertions.

#### Functional Requirements

- **Emotion & Bias Removal:** Detect and remove:
  - Emotionally charged adjectives ("controversial," "shocking," "shocking")
  - Loaded adverbs ("supposedly," "reportedly," "allegedly")
  - Ad Hominem attacks (attacks on character rather than argument)
  - Straw Man fallacies
  - Appeal to Authority fallacies
  - Begging the Question
- **Factual Assertion Extraction:** Convert narrative into subject-verb-object statements.
  - Input: _"Senator Smith's controversial proposal to gut environmental protections sparked outrage..."_
  - Output: _"Senator Smith introduced Bill 2024-456 on [Date]. The bill reduces EPA enforcement budget by $X."_
- **Provenance Scoring:** Assign confidence level:
  - **100%:** Direct quote from primary source
  - **80%:** Direct quote from named, identified source
  - **50%:** Unnamed but attributed source ("Officials said...")
  - **10%:** Pure speculation or opinion framed as fact

#### Technical Specification

- **Model:** Qwen2.5-Coder-7B or Llama 3.2-3B running locally via Ollama
- **Crate:** `ollama-rs`
- **Prompt Engineering:** Chain-of-Thought prompting to force step-by-step fallacy identification
- **Output Format:** JSON with fields: `original_sentence`, `fallacies_detected`, `cleaned_assertion`, `provenance_score`

---

### 4.3 Community Notes Integration

**Objective:** Append crowdsourced context and credibility signals to relevant URLs, claims, and documents.

#### Functional Requirements

- **Data Source:** Download X (Twitter) Community Notes database dumps (public, regularly updated).
- **URL Matching:** When user views a source, cross-check against Community Notes database.
- **Display:** If a Community Note exists for that URL or closely matching source, display it prominently:
  - Show the Note text
  - Show the agreement score (how many raters across diverse perspectives rated it "helpful")
  - Show the contributors' track record
- **Local Sync:** Periodically (daily) sync the latest Community Notes data from X.
- **Future:** Build Veracity's own community rating system using the same "bridging algorithm" as Community Notes.

#### Technical Specification

- **Data Source:** `https://communitynotes.x.com/guide/en/under-the-hood/download-data`
- **Storage:** SQLite table `community_notes` (note_id, article_url, note_text, helpful_score, harmful_score)
- **Matching Algorithm:** URL normalization + fuzzy matching (in case URL was shortened or modified)

---

### 4.4 Independent Source Discovery & Aggregation

**Objective:** Surface truth-seekers, investigative journalists, and independent researchers—not corporate media.

#### Functional Requirements

- **Substack & Independent Newsletter Discovery:**
  - User can search by journalist name or topic
  - App auto-generates RSS feed URL (`https://{journalist}.substack.com/feed`)
  - One-click subscription
- **Alternative Source Directory:**
  - ProPublica, Bellingcat, Forbidden Stories, Type Investigations, Injustice Watch, Unlimited Hangout, etc.
  - Curated list built into app (updatable via JSON feed)
- **Independent Blogger Feeds:** Support any Atom/RSS feed
- **Video Channel Detection:** Identify YouTube/Rumble/Odysee RSS feeds
- **Omission Monitor:**
  - Show what Independent sources are covering that MSM ignores
  - Highlight "Blindspot Stories"—important developments with zero MSM coverage

#### Technical Specification

- **Crate:** `feed-rs` for parsing
- **Storage:** SQLite table `subscriptions` (feed_url, source_type, journalist_name, topic_tags)
- **UI Feature:** Side-by-side comparison: MSM Narrative vs. Independent Narrative

---

### 4.5 Video Forensics & Metadata Extraction

**Objective:** Detect manipulated, out-of-context, or misdated video evidence.

#### Functional Requirements

- **Metadata Extraction:** When user adds a video link, extract:
  - Creation date (from file metadata)
  - Bitrate, codec, duration
  - Geolocation data (if embedded)
- **Deepfake Risk Flag:** Use computer vision to flag highly suspicious video characteristics (but do not claim to "detect deepfakes"—too unreliable; just flag for human review).
- **Reverse Image Search:** For video thumbnails/key frames, perform reverse image search to find first appearance online.
- **Timeline Mismatch Detection:** Flag if video claims to be "Recent Breaking News" but metadata shows it's 5+ years old.

#### Technical Specification

- **Crate:** `ez-ffmpeg` or `ffmpeg-suite-rs`
- **Backend:** System call to FFmpeg for deep metadata extraction
- **Storage:** SQLite table `video_artifacts` (url, duration, creation_date, codec, geolocation)
- **Reverse Search API:** Integration with Cloudsway Reverse Image Search or Google Cloud Vision API

---

### 4.6 Narrative Clustering & Visualization

**Objective:** Show competing narratives side-by-side, not by topic, but by framing.

#### Functional Requirements

- **Narrative Buckets:** Instead of grouping by topic ("Ukraine War"), group by _framing_:
  - **Narrative A:** "NATO aggression provoked Russian response" (RT, alternative sources)
  - **Narrative B:** "Unprovoked Russian invasion of sovereign nation" (CNN, BBC)
  - **Narrative C:** "Complex geopolitical situation with valid concerns on both sides" (NYT, moderate outlets)
- **Evidence Pool:** Below each narrative, list the actual _evidence_ (docs, videos, quotes) cited.
- **Missing Evidence:** Flag claims made without evidence (e.g., "Ukrainian bioweapons labs"—if circulated, show it has zero primary source support).
- **User Control:** Users can view narratives sorted by:
  - Dominant MSM sources
  - Alternative/Independent sources
  - Primary evidence density

#### Technical Specification

- **Clustering:** `smartcore` crate (K-Means or DBSCAN)
- **Features:** Embedding vectors (using locally cached BERT via `candle-core`)
- **UI:** Dashboard with collapsible narrative cards
- **Storage:** SQLite table `narratives` (narrative_id, primary_claim, supporting_evidence_ids, source_type_distribution)

---

### 4.7 Provenance Database & Citation Trail

**Objective:** Create a transparent, queryable database of facts, sources, and claims.

#### Functional Requirements

- **Structured Claims Storage:**
  - Subject (e.g., "Senator Smith")
  - Predicate (e.g., "introduced")
  - Object (e.g., "Bill 2024-456")
  - Date
  - Primary source URL
  - Is_hearsay (Boolean)
  - Community_note_id (if applicable)
- **Query Interface:** User can search:
  - "All claims about [Topic] from [Date Range]"
  - "All primary sources cited for [Claim]"
  - "All claims by [Source Name]"
- **Export:** User can export evidence trail as PDF or JSON for sharing/verification.

#### Technical Specification

- **Database Schema:**

```sql
CREATE TABLE claims (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    subject TEXT,
    predicate TEXT,
    object TEXT,
    claim_date DATE,
    primary_source_url TEXT,
    is_hearsay BOOLEAN,
    confidence_score INTEGER (0-100),
    community_note_id TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE evidence_chain (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    claim_id INTEGER,
    source_url TEXT,
    artifact_type TEXT (document, video, press_release, court_filing),
    depth INTEGER (0=primary, 1=secondary, 2=tertiary),
    FOREIGN KEY (claim_id) REFERENCES claims(id)
);

CREATE TABLE narratives (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    narrative_name TEXT,
    primary_claim TEXT,
    dominant_framing TEXT,
    claim_ids TEXT (JSON array of claim IDs),
    created_at TIMESTAMP
);
```

---

## 5. User Interface Specifications

### Primary UX Direction

The product should evolve from a feed-first forensic news app into a workspace-first research environment.

Primary UI model:

- left rail for workspaces, saved investigations, watched topics, and source sets
- center canvas for conversational research and streamed synthesis
- right rail for sources, evidence chains, trust signals, compare views, and extracted claims

Companion docs:

- `docs/ResearchEngineArchitecture.md`
- `docs/ResearchEngineEpics.md`
- `docs/ResearchEngineUIInformationArchitecture.md`

The screen concepts below remain useful as domain-specific reference views, especially for article-level investigations and evidence inspection.

### 5.1 Main Dashboard Layout

```
┌─────────────────────────────────────────────────────────────┐
│  VERACITY  [Search] [Settings] [Import Feed] [Community]    │
├─────────────────────────────────────────────────────────────┤
│ LEFT SIDEBAR          │  CENTER FEED              │ RIGHT    │
├──────────────────────┼───────────────────────────┼──────────┤
│ SUBSCRIPTIONS        │                           │ NARRATIVE│
│ ☐ Independent       │ [🔗 Article URL]         │ BUCKETS  │
│ ☐ ProPublica       │                           │          │
│ ☐ Bellingcat       │ NARRATIVE A (Alt Sources) │ Narrative│
│ ☐ Substack: ...    │ ☐ "NATO aggression..."  │ A: 40%  │
│                    │ 📄 Primary Sources: 3    │          │
│ MSM (Muted)        │ 🟢 Provenance: 85%      │ Narrative│
│ ☐ CNN              │                           │ B: 60%  │
│ ☐ BBC              │ NARRATIVE B (MSM)        │          │
│ ☐ Reuters          │ ☐ "Unprovoked invasion" │ Narrative│
│                    │ 📄 Primary Sources: 1    │ C: 15%  │
│ [+ Add Feed]       │ 🟠 Provenance: 45%      │          │
│                    │                           │          │
│                    │ [Expand] [Compare]       │          │
└──────────────────────┴───────────────────────────┴──────────┘
```

### 5.2 Article Detail View

```
┌─────────────────────────────────────────────────────────────┐
│ [← Back] "Controversial New Policy Announced" [Actions ▼]  │
├─────────────────────────────────────────────────────────────┤
│ Source: CNN | Jan 13, 2026                                  │
│ Provenance Score: 45% 🟠 [WHY?]                            │
│                                                              │
│ ⚠️  COMMUNITY NOTE (23k Found This Helpful)                │
│ "This article cites only unnamed officials. The actual...  │
│  bill text can be found at: [LINK TO CONGRESS.GOV]"        │
│                                                              │
│ NARRATIVE SEPARATION                                        │
│ ────────────────────────────────────────────────────────────│
│ ORIGINAL TEXT:                                              │
│ "Senator Smith's controversial proposal to gut...defense"  │
│                                                              │
│ CLEANED FACTS:                                              │
│ • Subject: Senator Smith                                   │
│ • Action: Introduced Bill 2024-456                        │
│ • Date: January 12, 2026                                   │
│ • Effect: Reduces EPA budget by $500M                     │
│                                                              │
│ DETECTED & REMOVED:                                         │
│ ❌ Loaded adjectives: "controversial," "gut"              │
│ ❌ Appeal to emotion: "sparked outrage"                    │
│                                                              │
│ PRIMARY SOURCES FOUND                                       │
│ ────────────────────────────────────────────────────────────│
│ 🔗 Congress.gov Bill Text (2024-456)                      │
│ 🔗 EPA Official Statement                                 │
│ 🔗 Senate Hearing Transcript (Jan 10)                     │
│                                                              │
│ NARRATIVE COMPARISON                                        │
│ ────────────────────────────────────────────────────────────│
│ Left Narrative:  "Attacking environmental protection"      │
│ Right Narrative: "Necessary budget correction"             │
│ Evidence Pool:   [5 docs] [3 videos] [2 quotes]          │
│                                                              │
│ HEARSAY ALERTS                                             │
│ ────────────────────────────────────────────────────────────│
│ ⚠️  "According to sources familiar..." - UNVERIFIED       │
│ ⚠️  "Reportedly, staffers said..." - SINGLE SOURCE ONLY   │
└─────────────────────────────────────────────────────────────┘
```

### 5.3 Evidence Trail View

```
┌─────────────────────────────────────────────────────────────┐
│ EVIDENCE CHAIN: "EPA Budget Reduction"                      │
├─────────────────────────────────────────────────────────────┤
│                                                              │
│ [CLAIM] EPA Budget Reduced by $500M                        │
│    ↓ (Reported by CNN)                                     │
│ [SECONDARY] CNN Article                                    │
│    ↓ (Cites)                                              │
│ [SECONDARY] Congress.gov Press Release                     │
│    ↓ (Link to)                                            │
│ [PRIMARY] Bill 2024-456 Full Text (PDF)                   │
│    ↓ (Signed by)                                          │
│ [PRIMARY] Presidential Signature Page (Artifact)           │
│                                                              │
│ [CONFIDENCE: 95%] ✅ VERIFIED                             │
│                                                              │
│ [EXPORT] [SHARE] [SAVE TO LIST]                           │
└─────────────────────────────────────────────────────────────┘
```

---

## 6. Data Architecture & Privacy

### 6.1 Local-First Processing

- **All processing happens on the user's machine.** No data is sent to cloud.
- Article text is read locally, passed to local LLM (Ollama), result stored in local SQLite.
- Community Notes data is downloaded once daily and cached locally.

### 6.2 Optional Sync (For Future)

- Users can optionally sync their "Narrative Clusters" to a decentralized network (e.g., IPFS, Nostr) for others to reference.
- **No personally identifiable information is ever collected or shared.**

### 6.3 Database Locations

- **Linux:** `~/.local/share/veracity/veracity.db`
- **Windows:** `%APPDATA%\Veracity\veracity.db`
- **macOS:** `~/Library/Application Support/Veracity/veracity.db`

---

## 7. Technical Architecture

### 7.1 Cargo Workspace Structure

```
veracity/
├── crates/
│   ├── core/              # Truth Engine (Shared logic)
│   │   ├── src/
│   │   │   ├── lib.rs
│   │   │   ├── ingestion.rs     (RSS, web scraping)
│   │   │   ├── processor.rs     (De-fluffing, fallacy detection)
│   │   │   ├── hunter.rs        (Primary source tracking)
│   │   │   ├── storage.rs       (SQLite models)
│   │   │   ├── community_notes.rs (CN sync & matching)
│   │   │   └── narrative.rs     (Clustering & analysis)
│   │   └── Cargo.toml
│   │
│   ├── desktop/           # Tauri Desktop App
│   │   ├── src/
│   │   │   ├── main.rs
│   │   │   ├── commands.rs      (Tauri commands binding to core)
│   │   │   └── menu.rs
│   │   ├── src-tauri/     (Tauri config)
│   │   └── Cargo.toml
│   │
│   ├── server/            # Future: Axum Web Server
│   │   ├── src/
│   │   │   ├── main.rs
│   │   │   ├── routes.rs        (REST API endpoints)
│   │   │   └── middleware.rs
│   │   └── Cargo.toml
│   │
│   └── frontend/          # UI (Svelte/React)
│       ├── src/
│       │   ├── components/
│       │   ├── stores/
│       │   └── App.svelte
│       └── package.json
│
└── Cargo.toml (workspace)
```

### 7.2 Key Rust Crates

```toml
[dependencies]
# Core
tokio = { version = "1", features = ["full"] }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
sqlx = { version = "0.7", features = ["sqlite", "runtime-tokio-native-tls"] }
rusqlite = { version = "0.31", features = ["bundled"] }

# RSS & Web
feed-rs = "0.2"
reqwest = { version = "0.11", features = ["json"] }
scraper = "0.19"

# Content Processing
readability_rust = "0.1"  # Mozilla Readability port

# AI/ML
ollama-rs = "0.3"
candle-core = "0.5"       # For BERT embeddings
smartcore = "0.3"         # For K-Means clustering

# Video Processing
ffmpeg = "0.5"

# Desktop (Tauri)
tauri = { version = "2.0", features = ["shell-open", "window-all"] }

# API Clients
google-cloud-vision = "0.17"  # For reverse image search

# Utilities
chrono = "0.4"
uuid = { version = "1", features = ["v4", "serde"] }
log = "0.4"
env_logger = "0.11"
anyhow = "1.0"
thiserror = "1.0"
lazy_static = "1.4"
```

### 7.3 Data Flow Diagram

```
USER INPUT (URL)
    ↓
    [Content Fetcher]
    ├→ reqwest (HTTP GET)
    ├→ Decode HTML
    └→ readability-rs (Clean content)
    ↓
    [De-Fluffing Engine]
    ├→ Send to Ollama (Qwen/Llama)
    ├→ Parse fallacies, adjectives
    └→ Output: Cleaned assertions
    ↓
    [Primary Source Hunter]
    ├→ Extract all hyperlinks
    ├→ Recursively follow links
    ├→ Classify artifact type
    └→ Build evidence chain
    ↓
    [Community Notes Matcher]
    ├→ Query local CN database
    ├→ URL normalization & fuzzy match
    └→ Attach note if found
    ↓
    [Narrative Clustering]
    ├→ Embed using BERT
    ├→ K-Means cluster
    ├→ Label narratives
    └→ Visualize
    ↓
    [Storage Layer]
    ├→ SQLite insert: claims, evidence_chain, narratives
    └→ User sees results
    ↓
    [UI Render]
    ├→ Dashboard with sidebars
    ├→ Article detail view
    └→ Evidence trail visualization
```

---

## 8. Development Roadmap

### Phase 1: MVP (Weeks 1-4) - Linux Desktop

**Goal:** Core truth engine with basic UI

**Week 1:**

- Set up Tauri v2 project structure
- Implement RSS feed ingestion (feed-rs)
- Basic SQLite schema
- UI scaffolding (Svelte)

**Week 2:**

- Integrate Ollama for de-fluffing
- Build Primary Source Hunter (recursive link following)
- Evidence chain storage

**Week 3:**

- Community Notes sync & matching
- Article detail view with narrative separation display
- Hearsay flagging

**Week 4:**

- Dashboard layout & narrative clustering (smartcore)
- Testing & optimization
- Binary release for CachyOS

### Phase 2: Enhancement (Weeks 5-8)

**Goal:** Video forensics, advanced narratives, independent source discovery

**Week 5:**

- Video metadata extraction (FFmpeg)
- Reverse image search integration
- Timeline mismatch detection

**Week 6:**

- Independent source discovery (Substack auto-detection)
- Omission Monitor ("What MSM is NOT covering")
- Source credibility database (MBFC API integration)

**Week 7:**

- Narrative refinement (better clustering algorithms)
- Export to PDF/JSON
- Advanced search & filtering

**Week 8:**

- Performance optimization
- User testing & feedback iteration
- macOS/Windows builds via Tauri

### Phase 3: Web & Monetization (Weeks 9-12)

**Goal:** Web version + business model

**Week 9-10:**

- Wrap core in Axum server
- Deploy to VPS (Oracle Cloud? Hetzner?)
- REST API documentation

**Week 11:**

- React frontend for web (code-share with Tauri frontend where possible)
- User accounts (OAuth)
- Sync mechanism

**Week 12:**

- Monetization layer (Freemium: Basic vs. Pro)
- Community rating system (own Community Notes alternative)
- Mobile Tauri support (Android/iOS)

---

## 9. Monetization Strategy

### 9.1 Free Tier

- RSS feed aggregation
- Basic primary source hunting
- Community Notes viewing
- Narrative viewing (read-only)
- Up to 50 articles/month analyzed

### 9.2 Pro Tier ($9.99/month)

- Unlimited article analysis
- Advanced narrative clustering
- Custom feed subscriptions (up to 100 feeds)
- Export to PDF/JSON
- Priority sync with Community Notes
- Personal annotation & saved evidence trails
- API access (for independent journalists)

### 9.3 Community Tier (Future)

- Contribute to Veracity's own Community Notes alternative
- Earn reputation badges
- Access to collaborative fact-checking projects

### 9.4 Revenue Model

- **SaaS Subscription:** 70% of revenue from Pro tier
- **API Licensing:** For newsrooms, researchers, organizations ($500–5000/month)
- **Donations/Patreon:** For transparency & sustainability

**Financial Projection:**

- 1,000 Pro users × $10/month = $10k/month (by Month 6)
- 50 API customers × $2k/month = $100k/month (by Month 12)

---

## 10. Success Metrics & KPIs

### User Engagement

- **Monthly Active Users (MAU):** 10k (6 months), 100k (12 months)
- **Avg. Articles Analyzed/User/Month:** 50+ (target)
- **Community Notes Sync Hit Rate:** >80% (articles with attached notes)
- **Primary Source Discovery Rate:** >90% (articles with at least one primary source found)

### Data Quality

- **Provenance Score Accuracy:** Validated against expert reviewers (target >90%)
- **Fallacy Detection F1-Score:** Tested against annotated dataset (target >0.85)
- **False Positive Rate (Hearsay Detection):** <5%

### Narrative Analysis

- **Narrative Cluster Coherence:** Using silhouette coefficient (target >0.6)
- **User Agreement with Cluster Labels:** Survey feedback (target >80%)

### Community Impact

- **Shared Evidence Trails:** Exported & cited by independent journalists
- **Community Notes Integration:** Organic growth in contributor submissions
- **Independent Media Amplification:** Clicks to independent sources vs. MSM (target 60/40)

---

## 11. Competitive Advantage

| Feature                      | Veracity              | Feedly      | Ground News        | Google Fact Check |
| ---------------------------- | --------------------- | ----------- | ------------------ | ----------------- |
| **Primary Source Hunting**   | ✅ Automatic          | ❌          | ❌                 | ❌                |
| **De-Fluffing**              | ✅ Local LLM          | ❌          | ❌                 | ❌                |
| **Community Notes**          | ✅ Integrated         | ❌          | ❌                 | ⚠️ API only       |
| **Narrative Analysis**       | ✅ Custom             | ❌          | ⚠️ Basic           | ❌                |
| **Video Forensics**          | ✅ Metadata & Reverse | ❌          | ❌                 | ❌                |
| **Independent Source Focus** | ✅ Built-in           | ❌          | ⚠️ Requires manual | ❌                |
| **Local-First Privacy**      | ✅ 100%               | ❌          | ❌                 | ❌                |
| **Open-Source**              | ✅ Planned            | ❌          | ❌                 | ✅ Limited        |
| **Linux First**              | ✅ Native             | ❌          | ❌                 | ❌                |
| **Multi-Platform**           | ✅ Desktop/Web/Mobile | ⚠️ Web only | ⚠️ Web only        | ⚠️ Web only       |

---

## 12. Risk Assessment & Mitigation

### Risk 1: LLM Hallucination in De-Fluffing

- **Impact:** Incorrectly removing factual content
- **Mitigation:** Human-in-the-loop validation; allow users to override; version all outputs

### Risk 2: Over-Reliance on Community Notes

- **Impact:** Limited coverage; X/Community Notes may change
- **Mitigation:** Build Veracity's own community rating layer; decentralize over time

### Risk 3: Primary Source Hunting Rabbit Holes

- **Impact:** Infinite recursion; performance degradation
- **Mitigation:** Set max depth (5 links); timeout (30 seconds); prioritize domain types

### Risk 4: Narrative Clustering Bias

- **Impact:** Clustering algorithm may inadvertently favor one narrative over another
- **Mitigation:** Transparent algorithm; user can manually adjust; use diverse feature sets (not just semantic similarity)

### Risk 5: Legal Liability

- **Impact:** Users misuse app to spread misinformation; platform liability
- **Mitigation:** Clear TOS; provide tools, not conclusions; never claim "truth" on user behalf; educate users on media literacy

### Risk 6: Adoption Barrier

- **Impact:** Users may distrust decentralized app; prefer established brands
- **Mitigation:** Extensive user onboarding; educational content; partnerships with independent journalists; transparency reports

---

## 13. Open Questions & Future Exploration

1. **Decentralization:** Should Veracity eventually decentralize its narrative database (IPFS/Nostr)?
2. **LLM Choice:** Qwen or Llama? Performance trade-offs for different user hardware?
3. **Community Rating:** How to avoid the same "consensus fallacy" with Veracity's own Community Notes?
4. **Monetization:** Freemium vs. fully open-source ad-supported?
5. **Partnerships:** License to newsrooms? NGOs? Academic institutions?
6. **International:** Support non-English languages? Regional bias databases?

---

## 14. Glossary

- **Primary Source:** Direct evidence (document, video, court filing, transcript, artifact)
- **Secondary Source:** News article, blog, commentary referencing primary sources
- **Hearsay:** Claims without attribution to verifiable source ("Anonymous officials said...")
- **Provenance:** Chain of custody; proof of where information originated
- **Narrative:** Frame or interpretation applied to facts (e.g., "NATO Aggression" vs. "Russian Invasion")
- **De-Fluffing:** Removal of emotional language, adjectives, logical fallacies
- **Community Notes:** X (Twitter)'s crowdsourced fact-checking system
- **Evidence Chain:** Visual representation of: Claim → News Article → Secondary Source → Primary Artifact
- **Omission Monitor:** Detection of major stories _not_ covered by mainstream media

---

## 15. Appendix: Sample Workflows

### Workflow 1: User Reads a CNN Article on "New EPA Rule"

1. User pastes URL into Veracity
2. App fetches article, runs readability-rs
3. Article text is cleaned
4. Ollama de-fluffs: Identifies "controversial," "slammed," "experts warn"
5. Primary Source Hunter finds:
   - Link to EPA.gov official rule text (PRIMARY)
   - Link to White House press release (PRIMARY)
   - Link to Industry Statement (SECONDARY)
6. Community Notes query finds 1 matching note from X ("This rule actually applies to...") - appended
7. Narrative clustering shows:
   - Environmentalist framing: "Dangerous rollback"
   - Industry framing: "Sensible relief"
   - Neutral framing: "Regulatory change with tradeoffs"
8. Evidence Pool displayed for each narrative
9. User can export the evidence trail as PDF to share

### Workflow 2: User Encounters "Breaking War Video"

1. User pastes YouTube link
2. App downloads metadata:
   - Video creation date: May 2019
   - Claimed context: "Latest from Ukraine War (2026)"
   - 🚩 **7-YEAR MISMATCH**
3. Reverse image search on key frames: Finds original 2019 posting
4. App flags: "This video is NOT recent. First appeared May 2019 in [different context]"
5. User is warned before sharing

### Workflow 3: User Builds Custom Narrative on "Inflation"

1. User searches: "Inflation causes"
2. Veracity shows 3 major narratives:
   - "Caused by excessive stimulus" (Right-leaning sources)
   - "Caused by supply chain issues" (Centrist sources)
   - "Caused by corporate greed" (Left-leaning sources)
3. User clicks each narrative bucket
4. Reads supporting evidence (actual economic data, not opinions)
5. Exports comparison as PDF for discussion with peers

---

## 16. Success Criteria (6-Month Checkpoint)

- ✅ Linux MVP fully functional and stable
- ✅ 1,000+ registered users
- ✅ Average provenance score accuracy >90% (expert validation)
- ✅ Primary source discovery working for >80% of articles
- ✅ Community Notes integration live and syncing daily
- ✅ Narrative clustering generating coherent, user-validated clusters
- ✅ Zero critical security issues
- ✅ Feature parity between Desktop and Web versions
- ✅ Positive user testimonials from independent journalists
- ✅ Media coverage in tech/journalism publications

---

## Document History

- **v1.0** (Jan 13, 2026): Initial BRD created by Development Team

---

_This document is a living artifact. Updates will be tracked and circulated to stakeholders quarterly._
