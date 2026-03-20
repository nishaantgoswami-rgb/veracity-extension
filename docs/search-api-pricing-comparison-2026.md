# Web Search API Pricing Comparison (March 2026)

## Summary Table

| Provider | Free Tier | Paid Pricing (per 1K queries) | Rate Limits | Notable Constraints |
|---|---|---|---|---|
| **Brave Search API** | $5 free credits/month (~1K queries) | $5/1K (Search), $4/1K (Answers) + $5/M tokens | 50 QPS (Search), 2 QPS (Answers) | Leading MCP search tool; includes Goggles custom reranking |
| **Google Custom Search JSON API** | 100 queries/day free | $5/1K queries | 10K queries/day max | **CLOSED to new customers.** Existing customers must migrate by Jan 1, 2027. Consider Vertex AI Search. |
| **Serper.dev** | 2,500 queries (one-time, no CC) | $0.30–$1.00/1K (volume-based) | QPS limits on lower tiers; up to 300 QPS at scale | Pay-as-you-go credits (6-month validity). Google SERP JSON only — no page content extraction. |
| **Bing Web Search API** | N/A (discontinued) | Was $15/1K before shutdown | N/A | **Discontinued Aug 2025.** Replacement: Azure AI Agents at $35/1K — not a standalone search API. |
| **Tavily** | 1,000 credits/month (free, no CC) | $0.005–$0.008/credit ($5–$16/1K searches) | Varies by plan | Basic search = 1 credit, Advanced = 2 credits. Also offers Extract, Map, Crawl, Research endpoints. |
| **SearXNG** | Unlimited (self-hosted) | $0 (open source) | Self-imposed only | Requires own infrastructure. Aggregates 242 engines. No API cost, but hosting/maintenance cost. |
| **Exa.ai** | 1,000 requests/month free | $7/1K (Search), $12/1K (Agentic/Deep), $1/1K (Contents) | 100 req/min (free tier) | Neural/semantic search. Startup/education grants ($1K credits). +$1/1K for summaries. |

---

## Detailed Breakdown

### 1. Brave Search API
- **URL**: https://brave.com/search/api/
- **Free tier**: $5 in free credits every month (auto-applied), roughly 1,000 search queries
- **Search endpoint**: $5 per 1,000 requests — returns URLs, text, news, images, metadata
- **Answers endpoint**: $4 per 1,000 requests + $5 per 1M input/output tokens — returns summarized answers with citations, streaming, OpenAI SDK compatible
- **Rate limits**: 50 QPS (Search), 2 QPS (Answers)
- **Features**: Goggles (custom reranking/filtering), extra snippets, schema-enriched results
- **Enterprise**: Custom terms, zero data retention, invoicing

### 2. Google Custom Search JSON API (Programmable Search Engine)
- **URL**: https://developers.google.com/custom-search/v1/overview
- **Free tier**: 100 queries/day
- **Paid**: $5 per 1,000 queries (up to 10K/day)
- **Volume discounts**: ~$4/1K (10K–100K/day), ~$3/1K (100K+/day) — reported but not officially confirmed for new signups
- **CRITICAL**: Closed to new customers. Existing customers have until January 1, 2027 to migrate.
- **Alternative**: Google recommends Vertex AI Search for up to 50 domains, or contact them for full web search solutions.

### 3. Serper.dev
- **URL**: https://serper.dev/
- **Free tier**: 2,500 queries one-time (no credit card required)
- **Pricing model**: Pay-as-you-go credit top-ups
  - Entry-level: ~$1.00/1K queries ($50 for 50K queries)
  - High volume: $0.30/1K queries
- **Credit validity**: 6 months
- **Rate limits**: QPS limits on lower tiers; up to 300 QPS at scale
- **Endpoints**: Search, Images, News, Maps, Places, Videos, Shopping, Scholar, Patents, Autocomplete
- **Constraint**: JSON SERP data only — does not extract page content (no Reader API)

### 4. Bing Web Search API (Microsoft Azure)
- **Status**: **DISCONTINUED** as of August 11, 2025
- **Previous pricing** (before shutdown): $15 per 1,000 queries (up from $3 after a 2023 price increase)
- **Replacement**: "Grounding with Bing" via Azure AI Agents — $35 per 1,000 queries
- **Constraint**: The replacement is not a standalone search API; it is an add-on for Azure AI Agents/select Microsoft products
- **Note**: Not viable as a general-purpose web search API anymore

### 5. Tavily
- **URL**: https://tavily.com/pricing
- **Free tier**: 1,000 API credits/month (no credit card required)
- **Credit costs**:

| Plan | Credits/month | Monthly Price | Per Credit |
|---|---|---|---|
| Researcher | 1,000 | Free | — |
| Project | 4,000 | $30 | $0.0075 |
| Bootstrap | 15,000 | $100 | $0.0067 |
| Startup | 38,000 | $220 | $0.0058 |
| Growth | 100,000 | $500 | $0.005 |
| Pay-as-you-go | Per usage | — | $0.008 |

- **Credit consumption**: Basic Search = 1 credit, Advanced Search = 2 credits, Extract = 1 credit per 5 URLs, Map = 1 credit per 10 pages
- **Effective cost**: Basic search = $0.005–$0.008/query ($5–$8/1K), Advanced = $0.01–$0.016/query ($10–$16/1K)
- **Features**: AI-optimized for RAG pipelines, real-time search, extraction, crawling, research endpoints

### 6. SearXNG (Self-Hosted)
- **URL**: https://docs.searxng.org/
- **Cost**: Free and open source (AGPL license)
- **Aggregation**: Meta-search engine aggregating up to 242 search engines
- **No API fees**: Zero per-query cost
- **Hidden costs**: Server hosting, maintenance, potential rate-limiting/blocking by upstream engines
- **Rate limits**: Self-configured; depends on upstream engine policies
- **Privacy**: No user tracking or profiling
- **Deployment**: Docker, bare metal, or use public instances (searx.space)
- **Constraint**: Quality depends on upstream engines; may get blocked by Google/Bing if query volume is high

### 7. Exa.ai (Neural Search)
- **URL**: https://exa.ai/pricing
- **Free tier**: 1,000 requests/month free (no credit card)
- **Startup/Education grants**: $1,000 in free credits
- **Pricing by endpoint**:

| Endpoint | Cost per 1K Requests |
|---|---|
| Search (1-10 results) | $7 |
| Agentic/Deep Search | $12 (+$3 with reasoning) |
| Contents | $1 per content type |
| Answer | $5 |
| Research (agent ops) | $5/search op, $5/page read, $5/1M reasoning tokens |

- **Additional**: +$1/1K for summaries, +$1/1K for additional results beyond 10
- **Rate limits**: 100 requests/minute (free tier)
- **Latency**: Search 100-1200ms, Agentic 4-30s, Contents 500ms
- **Features**: Neural/semantic search, structured output, deep mode for multi-step agents

---

## Recommendations by Use Case

| Use Case | Best Options | Why |
|---|---|---|
| **Lowest cost at scale** | Serper ($0.30/1K), SearXNG ($0) | Serper for managed; SearXNG if you can self-host |
| **AI/RAG pipelines** | Tavily, Brave, Exa | Purpose-built for LLM grounding with structured output |
| **Semantic/neural search** | Exa.ai | Only true neural search option; best for similarity-based queries |
| **Privacy-first** | SearXNG, Brave | SearXNG self-hosted; Brave has zero data retention (enterprise) |
| **Generous free tier** | Serper (2,500 one-time), Brave ($5/mo), Tavily (1K/mo), Exa (1K/mo) | All viable for prototyping |
| **Avoid** | Google CSE (sunsetting), Bing (discontinued) | Both are dead ends for new projects |

---

*Research conducted March 20, 2026. Prices subject to change — verify on provider websites before committing.*
