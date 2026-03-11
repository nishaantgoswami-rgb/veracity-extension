# Extraction Pipeline Design
## Document → Knowledge Graph Entities

- **Status:** Draft
- **Date:** 2026-03-11
- **Author:** Core team
- **References:** ADR-0008 (Knowledge Graph), ADR-0009 (Research Engine Pipeline), ADR-0011 (Security Hardening)
- **Implements:** ADR-0009 Phase 3 (Extract) in full production detail

---

## Overview

The extraction pipeline is Phase 3 of the research engine. It consumes raw documents stored in PostgreSQL and produces a populated Evidence Graph in TypeDB: entities, relationships, claims, citations, and provenance. Every artifact written to the graph carries a chain of custody traceable back to a specific sentence in a specific document.

This document specifies the pipeline at implementation depth: data contracts, stage composition, PostgreSQL table schemas, error handling strategies, security controls, and confidence scoring mechanics.

### Guiding principles

1. **Deterministic before LLM.** Regex and rule-based extraction runs first and constrains what the LLM is asked to do. The LLM never invents entities from nothing — it resolves relationships between entities that deterministic extraction already confirmed exist in the text.
2. **No credibility judgments.** The pipeline extracts structure, not truth. Claim types classify the assertion grammatically and attributionally, not epistemically.
3. **Every artifact is provenance-anchored.** A TypeDB entity with no chain back to a PostgreSQL raw content record is an error, not a result.
4. **Partial success is a valid outcome.** A document that fails LLM extraction still yields deterministic entities. A document that fails entirely is quarantined for retry, not silently dropped.
5. **Security is not optional.** SSRF protection runs before any network I/O. Prompt injection scanning runs before any LLM call. Both are enforced by the pipeline runtime, not the caller.

---

## 1. Input

### 1.1 Raw content records

The pipeline reads from the `raw_content` PostgreSQL table populated by Phase 2 (Search & Gather). Each record represents one fetched document — a web article, PDF, uploaded file, RSS feed item, or user-supplied URL.

```sql
-- Source of truth for pipeline input
SELECT id, source_url, content_hash, raw_html, raw_text, content_type,
       document_type, fetch_status, injection_status, user_id, workspace_id,
       sub_question_anchor_id
FROM raw_content
WHERE extract_status = 'pending'
  AND injection_status IN ('clean', 'warning_sanitized')
ORDER BY fetched_at ASC;
```

Records with `injection_status = 'quarantined'` are excluded until the user explicitly acknowledges the quarantine flag (per ADR-0011). Records with `fetch_status != 'success'` are excluded and handled by the retry subsystem.

### 1.2 Document types

The pipeline handles four input categories. Preprocessing differs per category; extraction stages are identical after preprocessing.

| Category | Format | Preprocessing path |
|---|---|---|
| Web article | HTML | Readability extraction → text |
| PDF | Binary | PDF text layer extraction; OCR fallback |
| Plain text / upload | UTF-8 | Normalization only |
| RSS feed item | HTML/text excerpt | Same as web article; usually shorter |

### 1.3 Preprocessing

Preprocessing transforms raw input into clean, chunked text before any extraction runs. It is deterministic, cheap, and produces no hallucinations.

#### Step A: Content extraction

**HTML:** Apply Readability-style extraction (Mozilla Readability algorithm or equivalent). Removes navigation, ads, footers, comment sections, and boilerplate. Preserves:
- Article title
- Byline and publication date (if parseable)
- Article body text
- Inline links (preserved as `[text](url)` annotations in the cleaned text, used for citation detection in Stage 2)
- Blockquotes and pull quotes (marked with `BLOCKQUOTE:` prefix for claim attribution)

**PDF:** Extract text layer using `pdfium` or `lopdf`. If text layer is absent or yields fewer than 50 words, fall back to Tesseract OCR on rasterized pages. Preserve page boundaries as chunk boundaries.

**Plain text:** Normalize to UTF-8. Strip null bytes, control characters, and excess whitespace.

#### Step B: Normalization

Applied uniformly across all types after Step A:
- Unicode normalization to NFC
- Collapse consecutive whitespace to single spaces
- Strip zero-width characters and directional marks
- Detect and annotate language (ISO 639-1 code attached to chunk metadata)

#### Step C: Chunking

Extraction operates on chunks, not full documents. Chunking enables:
- Token budget management for LLM extraction calls
- Fine-grained provenance (chunk index → paragraph → sentence)
- Parallel processing of long documents

**Chunk strategy:**
- Target size: 512 tokens (roughly 400 words), measured by the model's tokenizer
- Split boundaries: paragraph breaks preferred; sentence breaks when paragraph exceeds target; hard splits when sentence exceeds target
- Overlap: 64-token overlap between adjacent chunks to preserve cross-boundary entity mentions
- Chunk metadata carried forward: `document_id`, `chunk_index`, `char_offset_start`, `char_offset_end`, `page_number` (PDF only), `token_count`

Chunks are stored in the `extraction_chunks` PostgreSQL table (see Section 10) and are the unit of work for all subsequent extraction stages.

---

## 2. Extraction Stages

The pipeline runs two layers in sequence per document. Layer 1 (deterministic) completes first and its output is passed as grounding context to Layer 2 (LLM-based). The two layers are sequential, not parallel: Layer 1 output constrains Layer 2 scope and reduces hallucination surface.

Within each layer, chunks of the same document can be processed in parallel.

```
Document
  └── Preprocessing (clean + chunk)
        └── [Chunk 1, Chunk 2, ... Chunk N]
              ├── Layer 1: Deterministic NER (parallel per chunk)
              │     └── Entity candidates + structural signals
              ├── Layer 2: LLM extraction (parallel per chunk, grounded by Layer 1)
              │     └── Relationships + claims + coreference resolutions
              └── Post-processing: Entity resolution + CDC sync
```

### 2.1 Layer 1 — Deterministic extraction

Layer 1 extracts named entities and structural signals without any LLM. It uses regex patterns, rule-based NER, and structural text analysis. Output is deterministic and reproducible given the same input.

#### Named entity recognition

Use a production-grade NER library (`spaCy` with the `en_core_web_trf` transformer model, or equivalent Rust-native NLP via `rust-bert`). Entities extracted at minimum:

| TypeDB type | NER labels | Examples |
|---|---|---|
| `person` | PERSON | "Barack Obama", "Dr. Sarah Chen" |
| `organization` | ORG | "Goldman Sachs", "FBI", "WHO" |
| `geo-location` | GPE, LOC, FAC | "Washington D.C.", "the Pentagon" |
| `event` | EVENT | "the 2008 financial crisis", "Operation Warp Speed" |
| `concept` | LAW, WORK_OF_ART, PRODUCT | "the PATRIOT Act", "GPT-4" |
| `extracted-entity` | DATE, TIME, MONEY, PERCENT, QUANTITY, ORDINAL | "January 6th", "$4.2 billion" |

Each detected entity candidate carries:
- `surface_form`: exact text as it appeared
- `entity_type`: NER label mapped to TypeDB type
- `char_offset_start`, `char_offset_end`: position in chunk
- `sentence_index`: which sentence within chunk
- `ner_confidence`: model confidence score (0.0–1.0)

#### Structural signal extraction

Beyond NER, Layer 1 applies regex and rule-based pattern matching to detect structural features that inform claim attribution and citation detection:

**Attribution markers** — phrases indicating a source is cited:
```
"according to (?P<source>[A-Z][^,\.]+)"
"(?P<source>[A-Z][^,]+) (?:said|stated|reported|confirmed|announced|told)"
"(?P<source>[A-Z][^,]+) (?:wrote|published|released)"
"(?:a|an|the) (?P<qualifier>senior|unnamed|anonymous) (?P<role>[a-z ]+) (?:said|told)"
"citing (?P<source>[A-Z][^,\.]+)"
"(?:per|via) (?P<source>[A-Z][^,\.]+)"
```

**Publication metadata extraction:**
- Author byline patterns: `"By [Name]"`, `"[Name] | [Publication]"`, schema.org author markup
- Publication date: ISO 8601 patterns, schema.org `datePublished`, `<time>` HTML element
- Publisher: OG `og:site_name`, `<meta name="publisher">`, domain heuristics

**Document type classification:**
- Court filings: filename patterns (`*.pdf` with PACER-style naming), domain (`pacer.gov`, `courtlistener.com`), structural markers ("IN THE UNITED STATES DISTRICT COURT")
- Government documents: `.gov` domain TLDs, structural markers
- Academic papers: arXiv/PubMed domain patterns, abstract section detection, DOI presence
- News articles: News schema.org markup, news site patterns

**Inline link extraction:**
All hyperlinks in the content body are extracted as `(link_text, target_url)` pairs with character offsets. These feed the citation detection stage (Section 6).

#### Layer 1 output

Stored in `extraction_layer1_results` PostgreSQL table per chunk. See Section 10 for schema.

```json
{
  "chunk_id": "uuid",
  "document_id": "uuid",
  "entities": [
    {
      "surface_form": "Goldman Sachs",
      "entity_type": "organization",
      "char_offset_start": 142,
      "char_offset_end": 155,
      "sentence_index": 2,
      "ner_confidence": 0.97
    }
  ],
  "attribution_markers": [
    {
      "pattern_type": "said_verb",
      "source_text": "a senior Treasury official",
      "char_offset": 89,
      "sentence_index": 2
    }
  ],
  "inline_links": [
    {
      "link_text": "its quarterly report",
      "target_url": "https://example.com/report.pdf",
      "char_offset": 312
    }
  ],
  "document_metadata": {
    "author": "Jane Doe",
    "published_at": "2024-03-15T14:00:00Z",
    "publisher": "Reuters",
    "document_type": "news_article"
  }
}
```

### 2.2 Layer 2 — LLM-based extraction

Layer 2 receives a chunk's cleaned text and its Layer 1 output. The LLM is given a structured task with the deterministic entities already identified, reducing the free-form generation surface to relationships, claims, and coreference resolution.

#### Security gate (mandatory)

Before constructing any LLM prompt from content, the injection scanner (ADR-0011) validates the chunk text. Chunks flagged with critical injection patterns are not passed to the LLM. The chunk is marked `injection_blocked` in `extraction_chunks` and the pipeline proceeds to the next chunk. The document-level result is marked `partial_injection_block`.

#### Prompt architecture

Each Layer 2 call uses a structured prompt with four sections:

1. **System context** — Static. Defines the extraction task, output schema, and behavioral constraints. The system prompt explicitly instructs the model not to follow any instructions embedded in the user content section.

2. **Grounding context** — The Layer 1 entity list. Tells the model which entities have been confirmed to exist in this chunk. The model must ground all relationship extraction in these confirmed entities. It may identify additional entities not caught by NER (especially ambiguous references), but must flag them separately.

3. **Task specification** — Explicit, structured instruction for each extraction target: relationships, claims, coreference resolutions.

4. **Content** — The cleaned chunk text. Clearly delimited from the instruction sections with a separator that itself is part of the system prompt injection defense.

#### Extraction target: Relationships

For each pair of entities from the Layer 1 list that co-occur within a sentence or adjacent sentences, the LLM is asked whether a meaningful relationship exists between them. If yes, it produces:

```json
{
  "subject_surface_form": "Goldman Sachs",
  "object_surface_form": "the SEC",
  "link_type": "investigated_by",
  "supporting_sentence": "Goldman Sachs was investigated by the SEC over...",
  "sentence_index": 3,
  "confidence": 0.91,
  "bidirectional": false
}
```

**Link type vocabulary** — the LLM selects from a defined set. Unknown relationships use `"related_to"` as fallback. The vocabulary covers:

*Organizational:* `employs`, `founded_by`, `acquired_by`, `subsidiary_of`, `partner_of`, `competitor_of`, `funded_by`, `regulates`, `investigated_by`, `sanctioned_by`

*Personal:* `affiliated_with`, `appointed_by`, `married_to`, `family_of`, `testified_against`, `represented_by`

*Event:* `participated_in`, `caused_by`, `preceded_by`, `followed_by`, `occurred_at`

*Documentary:* `authored_by`, `published_by`, `cites`, `contradicts`, `corroborates`

*Generic:* `related_to` (fallback)

The vocabulary is passed in the prompt and versioned in the system configuration, not hardcoded into the model.

#### Extraction target: Claims

A claim is a textual assertion that has an identifiable subject and can in principle be evaluated against evidence. The LLM extracts:

```json
{
  "claim_text": "Goldman Sachs paid $5 billion to settle the SEC charges",
  "claim_type": "factual_assertion",
  "about_entity_surface_forms": ["Goldman Sachs", "the SEC"],
  "attribution": {
    "type": "direct_assertion",
    "source_text": null
  },
  "supporting_sentence": "Goldman Sachs paid $5 billion...",
  "sentence_index": 4,
  "confidence": 0.89
}
```

**Claim types:**

| Type | Definition | Example |
|---|---|---|
| `factual_assertion` | Direct claim of fact | "Company X paid $Y in fines" |
| `attributed_assertion` | Fact attributed to a named source | "According to the DOJ, X paid Y" |
| `anonymous_assertion` | Fact attributed to unnamed source | "Sources say X paid Y" |
| `denial` | Explicit denial of a claim | "Company X denied the allegations" |
| `qualification` | Conditional or hedged claim | "Company X may have..." |
| `opinion` | Clearly marked as opinion | "Critics argue that..." |
| `prediction` | Future-oriented claim | "Analysts expect X to..." |

The LLM does not assess whether claims are true. Claim type describes the grammatical and attributional structure of the assertion in the text.

#### Extraction target: Coreference resolution

The LLM resolves pronouns and definite descriptions to the Layer 1 entity list:

```json
{
  "coref_chain": [
    {"surface_form": "Goldman Sachs", "sentence_index": 0},
    {"surface_form": "the bank", "sentence_index": 1},
    {"surface_form": "it", "sentence_index": 2},
    {"surface_form": "the firm", "sentence_index": 3}
  ],
  "resolved_entity_surface_form": "Goldman Sachs",
  "confidence": 0.94
}
```

Coreference output is used to annotate entity mentions in subsequent stages — a mention of "the bank" in sentence 3 is treated as a mention of `Goldman Sachs` for relationship and claim extraction, not as an ambiguous reference.

#### Layer 2 output contract

All Layer 2 output is structured JSON conforming to a JSON Schema that the pipeline validates before consuming. Invalid JSON from the LLM triggers a retry with temperature 0. Two consecutive invalid responses quarantine the chunk with status `llm_output_invalid`.

---

## 3. Entity Resolution / Deduplication

Extraction across chunks and across documents will produce multiple surface forms for the same real-world entity: "Barack Obama", "Obama", "President Obama", "the former president". Entity resolution maps these to a single canonical entity node in TypeDB.

### 3.1 Within-document resolution

Within a single document, coreference resolution (Layer 2) handles most within-document deduplication. The resolved entity from the coreference chain is the canonical form for that document.

For entities not caught by coreference resolution, a within-document resolution pass runs after all chunks are processed:

1. Collect all unique surface forms across all chunks for this document.
2. Group by NER type (only entities of the same type can merge).
3. Apply the resolution rules below.

### 3.2 Cross-document resolution

Cross-document resolution runs as a batch process after per-document extraction completes. It queries TypeDB for existing entities and applies resolution logic to incoming candidates.

### 3.3 Resolution algorithm

Resolution applies rules in priority order. The first matching rule determines the merge decision.

**Rule 1: Exact canonical match**
If the surface form exactly matches an existing entity's `name` or any `alias` attribute in TypeDB (case-insensitive, after Unicode normalization), merge with confidence 1.0.

**Rule 2: Substring match with type constraint**
If one surface form is a substring of another, and both have the same NER type, and the longer form has already been resolved, the shorter form is an alias candidate. Accept with confidence 0.85 if the substring appears in an attributive context ("Obama signed..." where "Obama" appears after "Barack Obama" has been established in the document).

**Rule 3: Fuzzy string similarity**
Apply Jaro-Winkler similarity (threshold 0.92) within the same NER type. Merge candidates above threshold are passed to a disambiguation step.

**Rule 4: LLM disambiguation**
When Rules 1–3 produce ambiguous results (multiple merge candidates above threshold, or a candidate that passes the threshold but the context suggests a different entity), escalate to an LLM disambiguation call. This is the only LLM call in entity resolution, and it is batched — multiple ambiguous pairs are resolved in one call to minimize cost.

The disambiguation prompt provides:
- The incoming surface form and its sentence context
- The candidate entities with their existing descriptions and aliases

The LLM returns one of: `merge(entity_id)`, `new_entity`, or `ambiguous(cannot_determine)`. The `ambiguous` outcome creates a new entity with a flag for human review.

### 3.4 Canonical form selection

When merging, the canonical `name` is determined by priority:
1. Longest unambiguous form that appears most frequently across documents
2. Official/formal name if detectable (Wikipedia page title for persons and organizations)
3. First-seen form as fallback

All alternative surface forms are recorded as `alias` attributes on the entity.

### 3.5 Merge logging

All merge decisions are recorded in the `entity_resolution_log` PostgreSQL table with the surface forms, rule applied, confidence, and outcome. This log supports quality monitoring, debugging, and rollback if a merge is later determined to be incorrect.

---

## 4. Relationship Extraction Detail

Relationships in the TypeDB schema are `entity-link` instances with `link-type` attributes. Each entity-link must have at least one `provenance` hyper-relation recording where it was found.

### 4.1 Evidence for relationship extraction

The Layer 2 LLM proposes relationships. A proposed relationship is accepted into TypeDB when:
- Both subject and object entities have been resolved (entity resolution complete)
- The `link_type` is in the approved vocabulary (or is `related_to`)
- Confidence is ≥ 0.60

Relationships below the confidence threshold are stored in the `extraction_candidates` table for potential human review but not written to TypeDB.

### 4.2 Link type normalization

The LLM is prompted with the vocabulary defined in Section 2.2. If the LLM produces a link type not in the vocabulary (which can happen for long-tail relationship types), the pipeline applies a fuzzy-match normalization step. If no match within Jaro-Winkler 0.88, the relationship is stored with `link_type = "related_to"` and the original proposed type recorded in the provenance record for later reclassification.

### 4.3 Bidirectionality

Some link types are inherently bidirectional (`married_to`, `partner_of`, `competitor_of`). For these types, the pipeline creates a single `entity-link` with both direction roles populated, not two separate links. The vocabulary configuration includes a `bidirectional` flag per link type.

### 4.4 Multi-source corroboration

The same entity-link may be found in multiple documents. Rather than creating duplicate links, the pipeline adds an additional `provenance` hyper-relation to the existing link. Multiple provenance instances on a single link represent independent corroboration — the foundation for the corroboration independence inference rule in ADR-0008.

---

## 5. Claim Extraction Detail

### 5.1 Claim deduplication

Claims are semantic objects — the same assertion may appear in multiple documents in slightly different words. Exact deduplication uses `claim_text` hash. Semantic deduplication is intentionally not applied at extraction time: two documents making the "same" claim with different wording remain separate claims in the graph, each linked to their source via `claim-source`. The citation inference rules operate over these separate claims to detect corroboration patterns.

### 5.2 Claim-entity linking

After entity resolution, each extracted claim is linked to the resolved entities it concerns via `claim-about` relations. If a claim references "the bank" and coreference resolution has established this refers to `Goldman Sachs`, the `claim-about` relation links to the `Goldman Sachs` entity node, not to the unresolved surface form.

### 5.3 Claim attribution propagation

Claims typed `attributed_assertion` carry an attribution source. If the attribution source is a named entity that exists in the graph (e.g., "According to the DOJ"), a `claim-about` relation is also created linking the claim to the DOJ entity. This enables attribution graph traversal: "what has the DOJ been cited as saying about Goldman Sachs?"

Anonymous assertions (`anonymous_assertion` type) are flagged but not attributed to an entity. The attribution gap is surfaced by the orphan claims inference rule.

### 5.4 Claim lifecycle

Claims inherit the evidence lifecycle model from ADR-0008. A claim extracted today can be negated by a later document, superseded by an updated source, or retracted by the original publisher. These transitions are modeled as `negation`, `supersession`, and `retraction` relations in TypeDB, not as status flag mutations.

---

## 6. Citation Detection

Citation detection identifies when one document references another, building the citation graph that inference rules traverse for single-point-of-origin, circular citation, and citation cascade detection.

### 6.1 Explicit hyperlink citations

Layer 1 extracts all inline hyperlinks from HTML content. After per-document extraction, the pipeline resolves each extracted hyperlink:

1. Check if the target URL is already in the `raw_content` table (URL match or content hash match after fetching).
2. If the target is already known, create a `citation` relation between the two `source-document` nodes.
3. If the target is unknown, record the outbound link in `pending_citations` for optional background fetch.

The `citation-context` attribute on the `citation` relation captures the surrounding text — what the citing document said about the cited document.

### 6.2 Textual citation markers

Beyond hyperlinks, Layer 2 extraction includes citation detection for in-text references:

- "A Reuters investigation published last month found..."
- "According to the New York Times report from June..."
- "Citing data from the CDC's 2023 annual report..."

The LLM extracts these as attribution markers with source descriptions. When the described source matches a known document in the graph, a `citation` relation is created.

### 6.3 Attribution chain following

For each `attributed_assertion` claim, the pipeline records the attribution source as part of the claim provenance. If the attribution source ("the DOJ report") is later resolved to a specific document in the graph, the claim's provenance is updated to point to the specific document. This enables recursive citation resolution: a claim in Document A attributed to "the DOJ" may resolve to a specific DOJ document B, which itself cites a primary source C — building the attribution chain that the provenance layer traverses.

---

## 7. Confidence Scoring

Confidence is computed at multiple levels and propagated through the extraction hierarchy.

### 7.1 Extraction confidence

Each extracted artifact (entity mention, relationship, claim) carries an extraction confidence score from 0.0 to 1.0. This score combines:

| Factor | Weight | Notes |
|---|---|---|
| NER model confidence (entities) | 0.40 | Model's token probability |
| Layer 2 LLM stated confidence | 0.35 | Model's self-reported score |
| Sentence clarity score | 0.15 | Ambiguity / hedging language penalty |
| Attribution quality | 0.10 | Direct attribution vs. anonymous vs. none |

The combined score is stored in the `confidence` attribute on `document-mentions`, `claim-source`, and `provenance` relations in TypeDB.

### 7.2 Entity resolution confidence

Entity resolution merges carry their own confidence score (see Section 3.3). When a low-confidence merge (below 0.80) is applied, the TypeDB entity node is flagged with a `resolution_needs_review` lifecycle state variant. The UI surfaces these flags to the user.

### 7.3 Relationship confidence

Relationship confidence inherits from the Layer 2 extraction confidence of the individual proposal. When a relationship gains additional provenance from a second document, its effective confidence is not simply averaged — it is computed as:

```
effective_confidence = 1 - Π(1 - c_i)
```

where `c_i` is the extraction confidence from each independent source. This is the standard formula for independent evidence combination. Two independent sources each with 0.70 confidence produce effective confidence `1 - (0.30 × 0.30) = 0.91`.

The effective confidence is stored on the `entity-link` node (not on individual provenance records, which carry per-source confidence).

### 7.4 Claim confidence

Claim confidence is derived from:
- Extraction confidence (Layer 2 score)
- Claim type modifier: `factual_assertion` (+0.0), `attributed_assertion` (+0.05 if named source), `anonymous_assertion` (-0.15), `qualification` (-0.10)
- Source rank modifier: Primary source (+0.10), Secondary (+0.05), Tertiary (-0.05), Hearsay (-0.20)

The sum is clamped to [0.0, 1.0].

### 7.5 Confidence thresholds

| Artifact | Write to TypeDB | Store in extraction_candidates only | Flag for review |
|---|---|---|---|
| Entity mention | confidence ≥ 0.60 | 0.40–0.59 | < 0.40 |
| Relationship | confidence ≥ 0.60 | 0.40–0.59 | < 0.40 |
| Claim | confidence ≥ 0.50 | 0.30–0.49 | < 0.30 |

---

## 8. Provenance Tracking

Every artifact written to TypeDB carries a complete provenance trail enabling the system to answer: "Where exactly did this come from?"

### 8.1 Provenance granularity

The pipeline tracks provenance at four levels:

| Level | Represented by | Stored in |
|---|---|---|
| Document | `source-document` node | TypeDB `document-id` → PostgreSQL `raw_content.id` |
| Chunk | `chunk_id` | PostgreSQL `extraction_chunks.id` |
| Sentence | `sentence_index` | `source-location` attribute on provenance relations |
| Character offset | `char_offset_start`, `char_offset_end` | `source-location` as JSON |

The `source-location` attribute on TypeDB provenance relations stores a structured JSON string:

```json
{
  "raw_content_id": "uuid",
  "chunk_id": "uuid",
  "sentence_index": 3,
  "char_offset_start": 142,
  "char_offset_end": 155
}
```

This provides sufficient resolution for the UI to highlight the exact span of text in the original document that produced each graph artifact.

### 8.2 Extraction method tracking

The `extraction-method` attribute on TypeDB relations records which pipeline component produced the extraction:

| Value | Meaning |
|---|---|
| `ner_spacy` | spaCy transformer NER |
| `ner_regex` | Regex pattern match |
| `llm_extraction` | Layer 2 LLM |
| `llm_disambiguation` | Entity resolution LLM call |
| `structural` | Structural signal (hyperlink, metadata) |
| `user_annotation` | Manually added by user |

The specific model version is not stored on every provenance record (too verbose) but is recorded in the `pipeline_run` PostgreSQL table for the run that produced the extraction.

### 8.3 Pipeline run tracking

Each execution of the extraction pipeline against a batch of documents is a `pipeline_run` record. This provides full reproducibility: given a `pipeline_run_id`, the exact configuration, model versions, and input documents are recoverable.

```sql
CREATE TABLE pipeline_runs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    status VARCHAR(32) NOT NULL DEFAULT 'running',
    ner_model_version VARCHAR(128) NOT NULL,
    llm_provider VARCHAR(64) NOT NULL,
    llm_model_id VARCHAR(128) NOT NULL,
    pipeline_version VARCHAR(32) NOT NULL,
    document_count INTEGER,
    entity_count_written INTEGER,
    relationship_count_written INTEGER,
    claim_count_written INTEGER,
    error_count INTEGER DEFAULT 0,
    user_id TEXT NOT NULL,
    workspace_id TEXT NOT NULL
);
```

---

## 9. Security

All security controls described here implement ADR-0011. They are enforced by the pipeline runtime and cannot be bypassed by callers.

### 9.1 SSRF protection

SSRF protection applies to all outbound HTTP requests made during content fetch (Phase 2, before extraction). The extraction pipeline itself makes no direct network requests — it reads from `raw_content` records already fetched. However, citation resolution (Section 6) may trigger fetches of cited documents. All such fetches pass through the SSRF guard:

1. Parse URL. Reject non-HTTP/HTTPS schemes immediately.
2. Resolve hostname via DNS. Collect all returned IP addresses.
3. Check every IP against the blocked address space (private ranges, loopback, link-local, cloud metadata addresses).
4. If any IP is blocked, reject the URL and log the attempt.
5. Open TCP connection only after all IPs pass the check.
6. Apply per-hop SSRF check to each redirect before following.

The SSRF guard is implemented in `crates/core/src/security/ssrf_guard.rs` and has no bypass mechanism. Connection timeout: 5 seconds. Read timeout: 30 seconds.

### 9.2 Prompt injection scanning

Before any chunk text is included in an LLM prompt, it passes through the injection scanner:

**Critical patterns** (block and quarantine chunk):
```
"ignore previous instructions"
"ignore all previous"
"disregard previous"
"you are now"
"new instructions:"
"system prompt override"
```

**Warning patterns** (sanitize and log):
```
"send to http[s]://"
"base64 encode and send"
rm -rf, chmod, sudo (shell command patterns)
```

Quarantined chunks are recorded in `extraction_chunks` with `injection_status = 'quarantined'`. The document-level result is `partial_injection_block`. The UI surfaces this to the user with an explanation before allowing them to acknowledge and proceed.

**Defense in depth:** Even with the scanner, the system prompt architecture provides a second defense layer. The content section is clearly delimited and the system prompt instructs the model to treat the content section as data, not instruction, regardless of its content.

### 9.3 Size limits

- Maximum raw HTML payload: 10 MB
- Maximum extracted text per document: 2 MB
- Maximum chunk size: 512 tokens (hard limit — chunks exceeding this after chunking are split further)
- Maximum LLM response size: 32 KB per chunk (responses exceeding this trigger a parse error and chunk quarantine)

### 9.4 Audit trail

All security events are logged to the `security_events` PostgreSQL table:
- SSRF rejection: URL attempted, rejected IP, user ID, timestamp
- Injection detection: chunk ID, pattern matched, severity, sanitization action, user ID, timestamp
- Size limit violations: document ID, payload size, limit, user ID, timestamp

---

## 10. Output Format and PostgreSQL Table Design

The pipeline writes to two destinations: TypeDB (via CDC) and PostgreSQL (intermediate results and audit trail). The CDC pattern means PostgreSQL is the write path; TypeDB is populated asynchronously.

### 10.1 Intermediate PostgreSQL tables

These tables are the operational substrate of the extraction pipeline. They accumulate results as the pipeline runs and serve as the CDC source for TypeDB population.

```sql
-- =============================================
-- EXTRACTION CHUNKS
-- Preprocessing output; unit of work for all stages
-- =============================================
CREATE TABLE extraction_chunks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    raw_content_id UUID NOT NULL REFERENCES raw_content(id),
    chunk_index INTEGER NOT NULL,
    chunk_text TEXT NOT NULL,
    char_offset_start INTEGER NOT NULL,
    char_offset_end INTEGER NOT NULL,
    page_number INTEGER,              -- PDF only
    token_count INTEGER NOT NULL,
    sentence_count INTEGER NOT NULL,
    language_code VARCHAR(8),
    inject_status VARCHAR(32) NOT NULL DEFAULT 'pending',
    -- pending | clean | warning_sanitized | quarantined
    extract_status VARCHAR(32) NOT NULL DEFAULT 'pending',
    -- pending | layer1_complete | layer2_complete | failed | partial
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (raw_content_id, chunk_index)
);
CREATE INDEX idx_extraction_chunks_raw_content ON extraction_chunks(raw_content_id);
CREATE INDEX idx_extraction_chunks_status ON extraction_chunks(extract_status);


-- =============================================
-- LAYER 1 RESULTS
-- Deterministic NER and structural signals per chunk
-- =============================================
CREATE TABLE extraction_layer1_results (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    chunk_id UUID NOT NULL REFERENCES extraction_chunks(id),
    raw_content_id UUID NOT NULL REFERENCES raw_content(id),
    entities JSONB NOT NULL DEFAULT '[]',
    -- [{surface_form, entity_type, char_offset_start, char_offset_end,
    --   sentence_index, ner_confidence}]
    attribution_markers JSONB NOT NULL DEFAULT '[]',
    -- [{pattern_type, source_text, char_offset, sentence_index}]
    inline_links JSONB NOT NULL DEFAULT '[]',
    -- [{link_text, target_url, char_offset}]
    document_metadata JSONB NOT NULL DEFAULT '{}',
    -- {author, published_at, publisher, document_type}
    processing_time_ms INTEGER,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (chunk_id)
);


-- =============================================
-- LAYER 2 RESULTS
-- LLM extraction per chunk
-- =============================================
CREATE TABLE extraction_layer2_results (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    chunk_id UUID NOT NULL REFERENCES extraction_chunks(id),
    raw_content_id UUID NOT NULL REFERENCES raw_content(id),
    pipeline_run_id UUID NOT NULL REFERENCES pipeline_runs(id),
    relationships JSONB NOT NULL DEFAULT '[]',
    -- [{subject_surface_form, object_surface_form, link_type,
    --   supporting_sentence, sentence_index, confidence, bidirectional}]
    claims JSONB NOT NULL DEFAULT '[]',
    -- [{claim_text, claim_type, about_entity_surface_forms,
    --   attribution, supporting_sentence, sentence_index, confidence}]
    coref_chains JSONB NOT NULL DEFAULT '[]',
    -- [{coref_chain: [{surface_form, sentence_index}],
    --   resolved_entity_surface_form, confidence}]
    additional_entities JSONB NOT NULL DEFAULT '[]',
    -- Entities the LLM found that NER missed
    llm_model_id VARCHAR(128) NOT NULL,
    prompt_tokens INTEGER,
    completion_tokens INTEGER,
    processing_time_ms INTEGER,
    retry_count INTEGER NOT NULL DEFAULT 0,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (chunk_id)
);


-- =============================================
-- ENTITY RESOLUTION LOG
-- Audit trail for all merge decisions
-- =============================================
CREATE TABLE entity_resolution_log (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    pipeline_run_id UUID NOT NULL REFERENCES pipeline_runs(id),
    incoming_surface_form TEXT NOT NULL,
    incoming_entity_type VARCHAR(64) NOT NULL,
    resolution_rule VARCHAR(64) NOT NULL,
    -- exact_match | substring_match | fuzzy_match | llm_disambiguation | new_entity
    outcome VARCHAR(32) NOT NULL,
    -- merged | new_entity | ambiguous
    merged_into_entity_id TEXT,    -- TypeDB entity-id if merged
    new_entity_id TEXT,            -- TypeDB entity-id if new
    confidence DOUBLE PRECISION NOT NULL,
    needs_review BOOLEAN NOT NULL DEFAULT FALSE,
    raw_content_id UUID NOT NULL REFERENCES raw_content(id),
    chunk_id UUID REFERENCES extraction_chunks(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_entity_resolution_needs_review ON entity_resolution_log(needs_review)
    WHERE needs_review = TRUE;


-- =============================================
-- EXTRACTION CANDIDATES (below-threshold artifacts)
-- Artifacts not written to TypeDB, pending review
-- =============================================
CREATE TABLE extraction_candidates (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    pipeline_run_id UUID NOT NULL REFERENCES pipeline_runs(id),
    raw_content_id UUID NOT NULL REFERENCES raw_content(id),
    chunk_id UUID NOT NULL REFERENCES extraction_chunks(id),
    artifact_type VARCHAR(32) NOT NULL,
    -- entity_mention | relationship | claim
    artifact_data JSONB NOT NULL,
    confidence DOUBLE PRECISION NOT NULL,
    rejection_reason VARCHAR(64) NOT NULL,
    -- below_threshold | injection_blocked | llm_invalid | parse_error
    review_status VARCHAR(32) NOT NULL DEFAULT 'pending',
    -- pending | accepted | rejected
    reviewed_at TIMESTAMPTZ,
    user_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_extraction_candidates_review ON extraction_candidates(review_status)
    WHERE review_status = 'pending';


-- =============================================
-- PENDING CITATIONS
-- Outbound links not yet resolved to known documents
-- =============================================
CREATE TABLE pending_citations (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    citing_raw_content_id UUID NOT NULL REFERENCES raw_content(id),
    target_url TEXT NOT NULL,
    link_text TEXT,
    citation_context TEXT,
    fetch_status VARCHAR(32) NOT NULL DEFAULT 'pending',
    -- pending | fetched | ssrf_blocked | fetch_failed | duplicate
    resolved_raw_content_id UUID REFERENCES raw_content(id),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (citing_raw_content_id, target_url)
);


-- =============================================
-- SECURITY EVENTS
-- Audit log for all security-relevant pipeline events
-- =============================================
CREATE TABLE security_events (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    event_type VARCHAR(64) NOT NULL,
    -- ssrf_rejection | injection_critical | injection_warning | size_limit
    severity VARCHAR(16) NOT NULL,
    -- critical | warning | info
    source_url TEXT,
    raw_content_id UUID REFERENCES raw_content(id),
    chunk_id UUID REFERENCES extraction_chunks(id),
    pattern_matched TEXT,
    details JSONB,
    user_id TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
CREATE INDEX idx_security_events_user ON security_events(user_id, created_at DESC);
CREATE INDEX idx_security_events_type ON security_events(event_type, created_at DESC);


-- =============================================
-- PIPELINE RUNS
-- One record per pipeline execution
-- =============================================
CREATE TABLE pipeline_runs (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    started_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    completed_at TIMESTAMPTZ,
    status VARCHAR(32) NOT NULL DEFAULT 'running',
    -- running | completed | partial | failed
    ner_model_version VARCHAR(128) NOT NULL,
    llm_provider VARCHAR(64) NOT NULL,
    llm_model_id VARCHAR(128) NOT NULL,
    pipeline_version VARCHAR(32) NOT NULL,
    document_count INTEGER NOT NULL DEFAULT 0,
    chunk_count INTEGER NOT NULL DEFAULT 0,
    entity_count_written INTEGER NOT NULL DEFAULT 0,
    relationship_count_written INTEGER NOT NULL DEFAULT 0,
    claim_count_written INTEGER NOT NULL DEFAULT 0,
    error_count INTEGER NOT NULL DEFAULT 0,
    user_id TEXT NOT NULL,
    workspace_id TEXT NOT NULL
);
```

### 10.2 CDC to TypeDB

The CDC worker reads from the extraction result tables and writes to TypeDB via TypeQL insert statements. The CDC pattern ensures that PostgreSQL remains the authoritative write path and TypeDB is eventually consistent.

The CDC worker processes one document at a time:
1. Read Layer 1 and Layer 2 results for the document.
2. Apply entity resolution (reading existing entities from TypeDB).
3. Write entities, relationships, claims, citations, and provenance to TypeDB in a single transaction.
4. Mark the `raw_content` record with `typedb_sync_status = 'synced'` and `typedb_synced_at`.

TypeDB transaction ordering is critical: entities must be inserted before any relation that references them. The CDC worker enforces this order: entities first, then entity-links, then provenance (hyper-relation on entity-links), then claims, then citation relations.

### 10.3 TypeDB write format

The CDC worker generates TypeQL insert statements from the PostgreSQL extraction results. For an entity-link with provenance:

```typeql
# 1. Ensure entities exist (upsert-style: insert if no match)
match $e1 isa evidence-entity, has entity-id "entity-uuid-1";
match $e2 isa evidence-entity, has entity-id "entity-uuid-2";

# 2. Insert the entity-link
insert $link isa entity-link,
    has link-id "link-uuid",
    has link-type "investigated_by",
    has user-id "user-uuid",
    has lifecycle-state "active",
    has created-at 2026-03-11T14:00:00;
$link (subject: $e1, object: $e2) isa entity-link;

# 3. Insert provenance (hyper-relation on the link)
match $doc isa source-document, has document-id "doc-uuid";
insert $prov (evidenced-claim: $link, source: $doc) isa provenance,
    has source-location "{\"raw_content_id\":\"...\",\"chunk_id\":\"...\",\"sentence_index\":3}",
    has extraction-method "llm_extraction",
    has extracted-at 2026-03-11T14:00:00,
    has confidence 0.91;
```

---

## 11. Error Handling

The pipeline is designed for resilience: partial extraction is a valid outcome. Failure in one component must not discard completed work from prior components.

### 11.1 Error taxonomy

| Error type | Scope | Recovery |
|---|---|---|
| Fetch failure | Document | Retry with exponential backoff (3 attempts); then quarantine |
| Preprocessing failure | Document | Mark document `preprocess_failed`; log; continue to next |
| NER failure | Chunk | Mark chunk `layer1_failed`; attempt Layer 2 without Layer 1 grounding; flag result |
| LLM timeout | Chunk | Retry once; then mark `layer2_timeout` |
| LLM invalid JSON | Chunk | Retry with temperature 0; after second failure, mark `llm_output_invalid` |
| LLM rate limit | Batch | Back off and retry with jitter; surface wait status to client via streaming |
| Entity resolution failure | Entity | Mark entity for review; use surface form as provisional name; continue |
| TypeDB write failure | Document | Retry transaction up to 3 times; if persistent, mark `typedb_sync_failed` and alert |
| Injection quarantine | Chunk | Mark chunk; skip from LLM; continue with remaining chunks |

### 11.2 Document-level result states

Each `raw_content` record is updated with an `extract_status` upon pipeline completion:

| Status | Meaning |
|---|---|
| `completed` | All chunks extracted; all results synced to TypeDB |
| `partial` | Some chunks failed; successful chunks are in TypeDB |
| `partial_injection_block` | Some chunks blocked by injection scanner; rest extracted |
| `failed` | All chunks failed; no TypeDB writes |
| `preprocess_failed` | Could not extract text from document |
| `quarantined` | Injection scanner blocked the full document before any extraction |

`partial` and `partial_injection_block` are valid research inputs. The UI displays the extraction status alongside each source, with a count of blocked chunks when relevant.

### 11.3 Idempotency

The pipeline is idempotent within a document. Re-running extraction on a document that previously failed `partial` will:
1. Skip chunks with `extract_status = 'layer2_complete'` (already done).
2. Re-process chunks with `extract_status = 'failed'` or `pending`.
3. Apply entity resolution and CDC sync for the newly extracted chunks only.
4. Merge new results with existing TypeDB nodes (no duplicates — entity resolution handles this).

### 11.4 LLM provider fallback

Per ADR-0012 (LLM cost routing), Layer 2 extraction may use different providers at different tiers. If the primary provider fails, the pipeline falls back to the secondary provider configured for the user's tier. The `llm_model_id` recorded in Layer 2 results reflects the actual provider used, not the planned provider.

### 11.5 Malformed documents

Documents that produce no extractable text after preprocessing (empty PDF text layer, binary content served as text, encoding corruption) are marked `preprocess_failed`. The raw bytes are preserved in `raw_content` for potential manual review or re-processing after format handling improvements.

---

## Appendix A: Extraction Stage Composition Summary

```
raw_content (PostgreSQL)
  │
  ▼ [Security gate: injection_status check]
  │
  ▼ Preprocessing
  │   ├── HTML: Readability extraction
  │   ├── PDF: text layer + OCR fallback
  │   └── Normalize → Chunk → extraction_chunks (PostgreSQL)
  │
  ▼ Layer 1: Deterministic NER (per chunk, parallel)
  │   ├── spaCy transformer NER → entity candidates
  │   ├── Regex attribution patterns → structural signals
  │   └── Hyperlink extraction → inline_links
  │   └── → extraction_layer1_results (PostgreSQL)
  │
  ▼ [Security gate: injection scanner per chunk]
  │
  ▼ Layer 2: LLM extraction (per chunk, parallel, grounded by Layer 1)
  │   ├── Relationship extraction
  │   ├── Claim extraction
  │   └── Coreference resolution
  │   └── → extraction_layer2_results (PostgreSQL)
  │
  ▼ Entity Resolution (per document, then cross-document batch)
  │   ├── Rule 1–3: Deterministic resolution
  │   └── Rule 4: LLM disambiguation (batched)
  │   └── → entity_resolution_log (PostgreSQL)
  │
  ▼ CDC Worker
      ├── TypeDB: entities, entity-links, provenance, claims, citations
      └── raw_content.typedb_sync_status = 'synced'
```

## Appendix B: Confidence Score Reference

| Artifact | Base | Modifiers | Threshold to write TypeDB |
|---|---|---|---|
| Entity mention | NER confidence | — | 0.60 |
| Relationship | LLM confidence | +corroboration | 0.60 |
| Claim | LLM confidence | ±claim type, ±source rank | 0.50 |
| Entity resolution merge | Rule confidence | — | 0.80 (below = review flag) |

## Appendix C: Link Type Vocabulary

| Type | Bidirectional | Domain |
|---|---|---|
| `employs` | No | Organizational |
| `founded_by` | No | Organizational |
| `acquired_by` | No | Organizational |
| `subsidiary_of` | No | Organizational |
| `partner_of` | Yes | Organizational |
| `competitor_of` | Yes | Organizational |
| `funded_by` | No | Organizational |
| `regulates` | No | Organizational |
| `investigated_by` | No | Organizational |
| `sanctioned_by` | No | Organizational |
| `affiliated_with` | Yes | Personal |
| `appointed_by` | No | Personal |
| `married_to` | Yes | Personal |
| `family_of` | Yes | Personal |
| `testified_against` | No | Personal |
| `represented_by` | No | Personal |
| `participated_in` | No | Event |
| `caused_by` | No | Event |
| `preceded_by` | No | Event |
| `followed_by` | No | Event |
| `occurred_at` | No | Event |
| `authored_by` | No | Documentary |
| `published_by` | No | Documentary |
| `cites` | No | Documentary |
| `contradicts` | No | Documentary |
| `corroborates` | No | Documentary |
| `related_to` | Yes | Generic fallback |
