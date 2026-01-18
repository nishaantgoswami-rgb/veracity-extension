# Veracity API

Cloudflare Worker for news article credibility analysis using Groq LLM.

## Setup

### 1. Install dependencies

```bash
cd api
bun install
```

### 2. Configure Groq API Key

```bash
# Set your Groq API key as a secret
bunx wrangler secret put GROQ_API_KEY
# Paste your key when prompted
```

### 3. (Optional) Create KV namespace for caching

```bash
# Create the namespace
bunx wrangler kv:namespace create CACHE

# Copy the ID from output and update wrangler.toml:
# [[kv_namespaces]]
# binding = "CACHE"
# id = "your-namespace-id"
```

### 4. Deploy

```bash
# Test locally first
bun run dev

# Deploy to Cloudflare
bun run deploy
```

## API Endpoints

### POST /v1/analyze

Analyze an article for credibility.

**Request:**
```json
{
  "url": "https://example.com/article",
  "headline": "Article headline",
  "text": "Full article text...",
  "hostname": "example.com"
}
```

**Response:**
```json
{
  "score": 72,
  "sourceScore": 78,
  "claimsCount": 5,
  "emotionalLevel": "Low",
  "warnings": [],
  "claims": ["Claim 1", "Claim 2"],
  "summary": "Well-sourced article with balanced reporting",
  "analyzedAt": "2024-01-18T12:00:00.000Z"
}
```

### GET /v1/source-score?hostname=example.com

Get source reliability score.

**Response:**
```json
{
  "hostname": "thehindu.com",
  "score": 78
}
```

### GET /health

Health check endpoint.

## Source Scores

Curated database of Indian news source reliability:

| Source | Score | Category |
|--------|-------|----------|
| newslaundry.com | 80 | High |
| thehindu.com | 78 | High |
| scroll.in | 76 | High |
| indianexpress.com | 75 | High |
| thewire.in | 74 | High |
| ndtv.com | 68 | Medium |
| thequint.com | 67 | Medium |
| hindustantimes.com | 65 | Medium |
| timesnownews.com | 42 | Low |
| zeenews.india.com | 40 | Low |
| swarajyamag.com | 38 | Low |
| republicworld.com | 35 | Low |
| opindia.com | 25 | Low |

## Cost Estimation

- Groq: ~$0.05 per million input tokens
- Average article: ~2000 tokens
- Cost per article: ~$0.0001
- 10,000 articles/day = ~$1/day

With caching (1 hour TTL), viral articles are analyzed once and served from cache.
