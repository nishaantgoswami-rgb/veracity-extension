# ADR-0006: User Authentication & Subscription Architecture

**Status:** Proposed  
**Date:** January 14, 2026  
**Deciders:** Development Team  

## Context

Veracity needs to support both anonymous (no-login) and authenticated usage across desktop and web platforms, with a tiered subscription model for monetization.

### Current State

```
┌─────────────────────────────────────────────────────────────────┐
│                    CURRENT ARCHITECTURE                         │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  crates/core/          - Shared business logic                  │
│  ├── ingestion/        - RSS feeds, web scraping                │
│  ├── analysis/         - De-fluffing (Ollama)                   │
│  ├── provenance/       - Primary source hunting                 │
│  ├── community/        - Community Notes types & matching       │
│  ├── narrative/        - BERT embeddings + K-Means clustering   │
│  ├── discovery/        - Source catalog & feed finder           │
│  └── storage/          - SQLite repos (articles, claims, etc)   │
│                                                                 │
│  crates/desktop/       - Tauri v2 desktop app                   │
│  ├── commands.rs       - Tauri IPC commands                     │
│  └── ui/ (Svelte)      - Frontend components                    │
│                                                                 │
│  crates/server/        - VCN API (Community Notes only)         │
│  └── vcn.mahakalp.dev  - Rate-limited, API key auth             │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘

Data Flow (Current):
  Desktop App → Local Ollama → Local SQLite
  Desktop App → VCN API (hardcoded, no user auth)
```

### Problems with Current State

1. **No user accounts** - Can't sync across devices
2. **No web version** - Desktop only
3. **No monetization** - No subscription tiers
4. **VCN API key exposed** - Baked into desktop app binary
5. **No cloud LLM option** - Users without local Ollama can't use analysis

## Decision

Implement a three-tier subscription model with OAuth authentication, supporting both desktop and web platforms identically.

### Proposed Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    PROPOSED ARCHITECTURE                        │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  CLIENTS                                                        │
│  ────────────────────────────────────────────────────────────── │
│                                                                 │
│  Desktop App (Tauri)              Web App (Svelte)              │
│  ├── Local SQLite                 ├── Session storage only      │
│  ├── Local Ollama (optional)      ├── No local storage          │
│  └── Same Svelte UI               └── Same Svelte UI            │
│                                                                 │
│  Both support:                                                  │
│  ├── No-login mode (limited features)                           │
│  └── Logged-in mode (full features based on tier)               │
│                                                                 │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  BACKEND SERVICES                                               │
│  ────────────────────────────────────────────────────────────── │
│                                                                 │
│  api.veracity.life (NEW)                                        │
│  ├── Auth Service                                               │
│  │   ├── OAuth2 (Google, GitHub)                                │
│  │   ├── Magic Link (Email)                                     │
│  │   └── JWT session tokens                                     │
│  │                                                              │
│  ├── User Service                                               │
│  │   ├── Profile management                                     │
│  │   └── Settings sync                                          │
│  │                                                              │
│  ├── Subscription Service                                       │
│  │   ├── Razorpay integration                                   │
│  │   ├── PayPal integration                                     │
│  │   ├── Regional pricing                                       │
│  │   └── Webhook handlers                                       │
│  │                                                              │
│  ├── Sync Service                                               │
│  │   ├── News source subscriptions                              │
│  │   ├── User preferences                                       │
│  │   └── Analysis history                                       │
│  │                                                              │
│  └── Proxy Service                                              │
│      ├── VCN API proxy (hides API key)                          │
│      └── Cloud LLM proxy (for web users)                        │
│                                                                 │
│  vcn.veracity.life (EXISTING - migrate from mahakalp.dev)       │
│  └── Community Notes API (internal, not user-facing)            │
│                                                                 │
│  app.veracity.life (NEW)                                        │
│  └── Static hosting for web frontend                            │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

### User Modes & Features

```
┌─────────────────────────────────────────────────────────────────┐
│                         USER MODES                              │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  NO ACCOUNT (Anonymous)                                         │
│  ══════════════════════                                         │
│  Available on: Desktop & Web                                    │
│  Storage:      Desktop = Local SQLite                           │
│                Web = Session only (nothing persists)            │
│                                                                 │
│  Features:                                                      │
│  ├── [x] RSS feed ingestion                                     │
│  ├── [x] Article analysis (Desktop: local Ollama only)          │
│  ├── [x] Primary source hunting                                 │
│  ├── [x] Narrative clustering                                   │
│  ├── [x] Local news source subscriptions (Desktop only)         │
│  ├── [ ] Community Notes - REQUIRES LOGIN                       │
│  ├── [ ] Cross-device sync - REQUIRES LOGIN                     │
│  └── [ ] Cloud LLM - REQUIRES LOGIN                             │
│                                                                 │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  WITH ACCOUNT (OAuth Login)                                     │
│  ══════════════════════════                                     │
│  Available on: Desktop & Web                                    │
│  Storage:      Server-synced + Local cache (Desktop)            │
│                                                                 │
│  FREE TIER                                                      │
│  ─────────                                                      │
│  ├── Everything in Anonymous +                                  │
│  ├── [x] Community Notes integration                            │
│  ├── [x] Cloud sync (settings, sources)                         │
│  ├── [x] Cloud LLM analysis (for web / no local Ollama)         │
│  ├── [x] Works across devices                                   │
│  └── [ ] Rate limited (100 analyses/month)                      │
│                                                                 │
│  STANDARD TIER (Regional Pricing)                               │
│  ─────────────────────────────────                              │
│  ├── Everything in Free +                                       │
│  ├── [x] Higher rate limits (1000 analyses/month)               │
│  ├── [x] Priority processing                                    │
│  ├── [x] Export to PDF/JSON                                     │
│  └── [x] API access (personal use)                              │
│                                                                 │
│  PREMIUM TIER (Regional Pricing)                                │
│  ────────────────────────────────                               │
│  ├── Everything in Standard +                                   │
│  ├── [x] Unlimited analyses                                     │
│  ├── [x] Video forensics (Media Provenance Engine)              │
│  ├── [x] Advanced compute features                              │
│  ├── [x] Priority support                                       │
│  └── [x] API access (commercial use)                            │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

### Regional Pricing

```
┌─────────────────────────────────────────────────────────────────┐
│                    REGIONAL PRICING                             │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  Detection: IP Geolocation → Country → Pricing Tier             │
│  Override:  User can manually select country                    │
│                                                                 │
│  TIER 1: US, UK, EU, Canada, Australia                          │
│  ├── Standard: $9.99/month                                      │
│  └── Premium:  $24.99/month                                     │
│                                                                 │
│  TIER 2: LATAM, Southeast Asia, Eastern Europe                  │
│  ├── Standard: $4.99/month                                      │
│  └── Premium:  $12.99/month                                     │
│                                                                 │
│  TIER 3: India                                                  │
│  ├── Standard: ₹199/month (~$2.40)                              │
│  └── Premium:  ₹499/month (~$6.00)                              │
│                                                                 │
│  TIER 4: Rest of World                                          │
│  ├── Standard: $6.99/month                                      │
│  └── Premium:  $17.99/month                                     │
│                                                                 │
│  Payment Providers:                                             │
│  ├── Razorpay: India + International cards                      │
│  └── PayPal:   International fallback                           │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

### Database Schema (api.veracity.life)

```sql
-- Users
CREATE TABLE users (
    id TEXT PRIMARY KEY,  -- UUID
    email TEXT UNIQUE NOT NULL,
    name TEXT,
    avatar_url TEXT,
    oauth_provider TEXT,  -- 'google', 'github', 'email'
    oauth_id TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- Sessions
CREATE TABLE sessions (
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id),
    token_hash TEXT NOT NULL,
    expires_at TIMESTAMP NOT NULL,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- Subscriptions
CREATE TABLE subscriptions (
    id TEXT PRIMARY KEY,
    user_id TEXT UNIQUE NOT NULL REFERENCES users(id),
    plan TEXT NOT NULL DEFAULT 'free',  -- 'free', 'standard', 'premium'
    status TEXT NOT NULL DEFAULT 'active',  -- 'active', 'cancelled', 'past_due'
    payment_provider TEXT,  -- 'razorpay', 'paypal'
    provider_subscription_id TEXT,
    current_period_start TIMESTAMP,
    current_period_end TIMESTAMP,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

-- Pricing
CREATE TABLE pricing (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    country_code TEXT NOT NULL,
    plan TEXT NOT NULL,
    amount INTEGER NOT NULL,  -- in smallest currency unit (cents/paise)
    currency TEXT NOT NULL,
    UNIQUE(country_code, plan)
);

-- User Sync Data
CREATE TABLE user_profiles (
    user_id TEXT PRIMARY KEY REFERENCES users(id),
    settings JSONB,  -- user preferences
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);

CREATE TABLE user_subscriptions (  -- news source subscriptions, not payment
    id TEXT PRIMARY KEY,
    user_id TEXT NOT NULL REFERENCES users(id),
    feed_url TEXT NOT NULL,
    source_name TEXT,
    source_type TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    UNIQUE(user_id, feed_url)
);

-- Usage Tracking (for rate limiting)
CREATE TABLE usage (
    user_id TEXT NOT NULL REFERENCES users(id),
    month TEXT NOT NULL,  -- 'YYYY-MM'
    analyses_count INTEGER DEFAULT 0,
    PRIMARY KEY (user_id, month)
);
```

### API Endpoints (api.veracity.life)

```
Authentication
──────────────
POST   /auth/oauth/google     - Initiate Google OAuth
POST   /auth/oauth/github     - Initiate GitHub OAuth
POST   /auth/magic-link       - Send magic link email
GET    /auth/callback         - OAuth callback
POST   /auth/verify           - Verify magic link token
GET    /auth/me               - Get current user
POST   /auth/logout           - Logout (invalidate session)
POST   /auth/refresh          - Refresh JWT token

User Management
───────────────
GET    /users/profile         - Get synced profile
PUT    /users/profile         - Update profile
GET    /users/sources         - Get news source subscriptions
POST   /users/sources         - Add news source
DELETE /users/sources/:id     - Remove news source

Subscriptions
─────────────
GET    /subscriptions/plans   - List plans (with regional pricing)
POST   /subscriptions/checkout - Create checkout session
POST   /subscriptions/webhook/razorpay - Razorpay webhook
POST   /subscriptions/webhook/paypal   - PayPal webhook
GET    /subscriptions/status  - Get subscription status
POST   /subscriptions/cancel  - Cancel subscription

Sync
────
GET    /sync/pull             - Pull changes since timestamp
POST   /sync/push             - Push local changes

Proxy (for logged-in users)
─────
GET    /proxy/vcn/notes       - Proxy to VCN API
POST   /proxy/llm/analyze     - Cloud LLM analysis
```

### Client Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                    CLIENT ARCHITECTURE                          │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  Shared Svelte Components (crates/desktop/ui)                   │
│  ├── App.svelte                                                 │
│  ├── components/                                                │
│  │   ├── auth/                                                  │
│  │   │   ├── LoginModal.svelte                                  │
│  │   │   ├── AccountMenu.svelte                                 │
│  │   │   └── SubscriptionBadge.svelte                           │
│  │   ├── feed/                                                  │
│  │   ├── analysis/                                              │
│  │   └── ...                                                    │
│  └── stores/                                                    │
│      ├── auth.ts           - Auth state (user, session)         │
│      ├── subscription.ts   - Subscription status                │
│      └── sync.ts           - Sync state                         │
│                                                                 │
│  Platform Abstraction Layer                                     │
│  ├── api.ts                - HTTP client (same for both)        │
│  └── platform.ts           - Platform detection & adapters      │
│      ├── isDesktop()                                            │
│      ├── storage.get/set() - localStorage vs Tauri store        │
│      ├── ollama.analyze()  - Local Ollama (desktop only)        │
│      └── secureStore.*     - Credentials (Tauri keyring)        │
│                                                                 │
│  Desktop-Specific (Tauri)                                       │
│  ├── Local SQLite via Tauri commands                            │
│  ├── Local Ollama integration                                   │
│  ├── Secure credential storage                                  │
│  └── Auto-updater                                               │
│                                                                 │
│  Web-Specific                                                   │
│  ├── All storage via API                                        │
│  ├── LLM via cloud proxy                                        │
│  └── Session-only for anonymous                                 │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

### Data Flow

```
┌─────────────────────────────────────────────────────────────────┐
│                       DATA FLOWS                                │
├─────────────────────────────────────────────────────────────────┤
│                                                                 │
│  ANONYMOUS USER (Desktop)                                       │
│  ─────────────────────────                                      │
│  User → Desktop App → Local Ollama → Local SQLite               │
│                    → Primary Source Hunter (direct)             │
│                    → Narrative Clustering (local)               │
│  NO: Community Notes, Sync, Cloud LLM                           │
│                                                                 │
│  ANONYMOUS USER (Web)                                           │
│  ────────────────────                                           │
│  User → Web App → Session Storage (temp)                        │
│               → Primary Source Hunter (direct)                  │
│  NO: LLM Analysis, Community Notes, Sync, Persistence           │
│                                                                 │
│  LOGGED IN USER (Desktop, Free)                                 │
│  ──────────────────────────────                                 │
│  User → Desktop App → Local Ollama OR api.veracity.life/llm     │
│                    → api.veracity.life/vcn (Community Notes)    │
│                    → api.veracity.life/sync (bidirectional)     │
│                    → Local SQLite (cache)                       │
│                                                                 │
│  LOGGED IN USER (Web, Free)                                     │
│  ─────────────────────────                                      │
│  User → Web App → api.veracity.life/llm (Cloud LLM)             │
│               → api.veracity.life/vcn (Community Notes)         │
│               → api.veracity.life/sync (all storage)            │
│                                                                 │
│  PREMIUM USER                                                   │
│  ────────────                                                   │
│  Same as Free + Video Forensics compute jobs                    │
│  → compute.veracity.life (heavy processing)                     │
│                                                                 │
└─────────────────────────────────────────────────────────────────┘
```

## Consequences

### Positive
- Users can use app without login (privacy-focused)
- Cross-platform feature parity
- Sustainable monetization model
- Regional pricing for global accessibility
- API keys never exposed to clients

### Negative
- Increased infrastructure complexity
- Need to maintain two payment providers
- Sync conflict resolution complexity
- Cloud LLM costs for free tier users

### Risks
- OAuth provider changes/deprecation
- Payment provider fee increases
- Regional pricing arbitrage (VPN users)
- Cloud LLM rate limiting / costs

## Implementation Order

1. **api.veracity.life skeleton** (Axum server)
2. **OAuth authentication** (Google, GitHub, Email)
3. **User profile sync** (settings, sources)
4. **Subscription management** (Razorpay, PayPal)
5. **Login UI** (desktop & web)
6. **Web deployment** (app.veracity.life)
7. **Feature gating** (tier-based access)
8. **Regional pricing** (IP detection, pricing table)
9. **Migrate VCN** (vcn.mahakalp.dev → vcn.veracity.life)

## References

- [ADR-0003: Local-First SQLite](./0003-local-first-sqlite.md)
- [ADR-0005: Community Notes Integration](./0005-community-notes-integration.md)
- [Veracity BRD Section 9: Monetization](./VeracityBRD.md#9-monetization-strategy)
