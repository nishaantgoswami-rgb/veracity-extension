# Veracity — Brutal Review (Lead Reviewer Final)

> Method: 10 adversarial finders (subsystem + cross-cutting) → each finding independently skeptic-verified against the real code → refutations dropped → synthesis. 78 findings survived verification: **7 critical, 26 high, 31 medium, 14 low.** Generated 2026-06-01.

## 1. Verdict

**Not production-ready. This is a working prototype with a load-bearing security and data-integrity hole in its flagship feature.** The Inquiry/search, Razorpay payments, and JWT auth *core* are genuinely well-built (parameterized SQL throughout, constant-time HMAC, required secrets, no committed app keys). But the multi-tenancy story is broken in at least five independent places, the desktop app has a clean XSS→IPC compromise chain, and — most damning — **the Investigation Engine's knowledge-graph persistence cannot work at all**: the engine writes KG rows keyed by a workspace UUID into a table whose foreign key points at a different table (`focuses`) using an incompatible TEXT id format, so every KG write throws a `ForeignKeyViolation`. The single biggest risk is that the product's headline "evolving knowledge graph" investigation tier persists nothing and silently fails, while a parallel split-brain data model (two KG repos, two id spaces, dead `/api/graph/*` frontend) rots underneath it. Ship-blocking work measured in weeks, not days.

---

## 2. Critical & High Findings

### CRITICAL

**C1. Split-brain durable object: engine writes KG keyed by a workspace UUID into a TEXT-id `focuses` FK — every write violates the foreign key**
`engine/src/api/investigation_engine.py:68`; `engine/src/migrations/005_kg_tables.sql:6`
```python
engine = EngineRegistry.start(workspace_id, ..., focus_id=workspace_id, user_id=x_user_id, ...)
```
```sql
focus_id  TEXT  NOT NULL REFERENCES focuses(id) ON DELETE CASCADE,
```
The id spaces are disjoint: `workspaces.id` is `UUID PRIMARY KEY DEFAULT gen_random_uuid()` (`crates/core/src/storage/postgres/schema.sql:7`), while `focuses.id` is `f"foc_{int(time.time())}_{uuid.uuid4().hex[:6]}"` (`focus_repo.py:19`). The engine aliases the validated workspace UUID as `focus_id` and `upsert_node` INSERTs it into `kg_nodes.focus_id`, which FKs to `focuses(id)`. No code path creates a `focuses` row with a workspace UUID id. **Impact:** every engine KG persist raises `ForeignKeyViolation`; the autonomous investigation produces zero durable graph. **Fix:** pick ONE canonical table — either repoint `kg_nodes/kg_edges` FK at `workspaces(id)` and drop `focuses`, or have promotion create a backing `focuses` row and carry both ids explicitly. Stop silently aliasing `workspace_id` as `focus_id`.

**C2. Cross-tenant IDOR: all `/api/workspaces/*` single-item ops have no ownership scoping**
`crates/api/src/routes/api/workspaces.rs:84`
```rust
async fn delete_workspace(State(state): State<AppState>, Path(id): Path<String>) -> RouteResult<bool> {
    veracity_service::workspace::delete_workspace(&state.service, &id).await...
}
```
`delete_workspace`, `get_workspace_detail`, `update_workspace`, `get_workspace_sources`, `add_workspace_source`, `get_workspace_notes`, `add_workspace_note` take only `State + Path(id)` — **never `AuthUser`** — while `get_workspaces` (line 42) and `create_workspace` (line 65) correctly pass `Some(user.id)`. The repo query is `DELETE FROM workspaces WHERE id = $1` with no owner filter. **Impact:** any authenticated tenant can read, mutate, or permanently delete any other tenant's workspace by supplying its UUID. The list/single-item parity gap proves this was an omission, not a design. **Fix:** thread `AuthUser` into every handler; scope `WHERE id = $1 AND user_id = $2`; return NotFound on owner mismatch.

**C3. Investigation engine has zero authentication; trusts a spoofable `X-User-Id` header defaulting to `anonymous`**
`engine/src/main.py:79`; `engine/src/provenance/routes.py:27`
The entire FastAPI engine mounts `/api/v1` with no auth middleware, no `Depends` security, no CORS — every route derives tenant identity from `x_user_id: str = Header(default="anonymous")`. **Reachability (honest):** the engine is `expose: "8000"` in docker-compose (internal network only), so this is **not internet-facing** — exploitation requires being on the Docker backend network (a compromised sibling container or the SSRF chain below). Still critical as a single-layer model: the Rust gateway is the *only* thing between an attacker and full cross-tenant read/write. **Fix:** require a shared service token (or end-to-end JWT) on every engine route; reject requests with no verified user instead of defaulting to `anonymous`.

**C4. SSRF: provenance tracer recursively fetches arbitrary user-supplied URLs, no IP/host allowlist**
`engine/src/provenance/tracer.py:74`, `:226`; `engine/src/orchestrator/tools/scrape_url.py:35`
```python
async with httpx.AsyncClient(follow_redirects=True, headers={"User-Agent": _USER_AGENT}) as client:
    fetch_count = await self._trace_bfs(dag, claim_text, source_urls, client)
```
`POST /api/v1/investigation/{id}/provenance/trace` takes arbitrary `source_urls`, fetches them server-side (up to `max_fetches=50`), extracts links from returned HTML, and **recursively fetches those too** with `follow_redirects=True`. The only URL filtering (`citation_extractor.py`) just drops non-http(s) schemes — it does NOT block `169.254.169.254`, `postgres:5432`, `falkordb:6379`, or `localhost`, and isn't applied to the initial URLs at all. Reachable from the authenticated Rust proxy (`provenance.rs:70`). **Impact:** hit cloud metadata / internal services and exfiltrate response bodies in the DAG; recursion amplifies one planted link into deep internal scanning. **Fix:** resolve host and reject private/loopback/link-local/metadata ranges before each fetch, re-validate after redirects, allow only http/https.

**C5. Stored/reflected XSS → Tauri IPC abuse: unsanitized `marked.parse()` + `csp: null` + `withGlobalTauri: true`**
`crates/desktop/ui/src/lib/components/investigation/ResultMessage.svelte:23`, `InquiryChatResponse.svelte:64`; `crates/desktop/tauri.conf.json:13,29`
```js
function renderMarkdown(text) { return marked.parse(text, { async: false }); }
// ...{@html renderMarkdown(result.summary)}
```
marked is `^17.0.4` (does NOT escape raw HTML by default), there is **no DOMPurify/sanitize anywhere** in `crates/desktop/ui/src`, `csp: null`, `withGlobalTauri: true`, and `shell:allow-open` is granted. Five `{@html}` sinks (ResultMessage, ModeAnswer ×2, InquiryChatResponse, ResearchWorkspace) render LLM/web-synthesized content raw. **Impact:** a malicious page the engine scrapes can inject `<img onerror=...>`; with no CSP the inline handler fires, and `window.__TAURI__.invoke(...)` reaches granted commands — `get_llm_settings` (steal API key), `scrape_article`/`extract_video_metadata` (SSRF proxy), `shell:allow-open`. Content-XSS escalated to desktop-app compromise. Note `InquiryChatResponse.svelte:36` also interpolates `source.url`/`source.title` into raw HTML attributes — escaping the markdown body alone is insufficient; treat as one fix. **Fix:** pipe all five sinks through DOMPurify in a shared helper; set a restrictive CSP; drop `withGlobalTauri` unless required; scope shell permissions.

### HIGH

**H1. Researcher-engine control endpoints check workspace TYPE but never OWNERSHIP**
`crates/api/src/routes/api/investigate.rs:43` (`validate_investigation_workspace`), handlers at `:770/818/869/917/974`
```rust
match state.service.workspaces.get_by_id(workspace_id).await {
    Ok(Some(ws)) if ws.workspace_type == "investigation" => Ok(()),  // NO user_id check
```
`start/pause/resume/stop/stream/status` take only `State + Path(workspace_id)` — none extract `AuthUser`. **Impact:** any authenticated user can stream another tenant's live evolving KG and pause/stop/resume their autonomous investigation. The sibling `verify_focus_ownership` proves the correct pattern was available and skipped. **Fix:** extract `AuthUser`, verify ownership before proxying; forward + enforce `X-User-Id` engine-side.

**H2. `GET /investigate/{id}` returns another tenant's result — in-memory lookup ignores `user_id`**
`engine/src/investigation_store.py:118-139`; `engine/src/api/__init__.py:174-190`
```python
async def get_result_async(self, investigation_id):
    result = self._results.get(investigation_id)
    if result is not None: return result   # returned regardless of user
```
The endpoint accepts `x_user_id` but **never passes it** to the store on the in-memory path (the common case right after completion). The Rust proxy forwards the header but does no ownership check itself. **Impact:** supply any investigation UUID, get another tenant's full result. `/stream` shares the flaw. **Fix:** make `get_result_async` require and compare `user_id`; persist the owner; 404 on mismatch.

**H3. Engine activity log cross-tenant readable; gateway proxy skips its own ownership check**
`engine/src/api/activity.py:11-25`; `crates/api/src/routes/api/investigate.rs:2051-2089`
`list_activity` takes no `x_user_id`; `list_activities` is `WHERE focus_id = $1` only. The gateway's `proxy_focus_activity` extracts `AuthUser` but — unlike every KG handler — **never calls `verify_focus_ownership`** before forwarding. **Impact:** `GET /focuses/{id}/activity` leaks any focus's activity log cross-tenant *through the authenticated production gateway*. **Fix:** add `verify_focus_ownership` to `proxy_focus_activity`; scope `list_activities` by user via JOIN on `focuses`.

**H4. `ResearcherEngine.resume()` spawns a second concurrent `_run_loop`**
`engine/src/orchestrator/researcher_engine.py:94-100`
```python
def resume(self):
    if self.state == EngineState.PAUSED:
        self.state = EngineState.ACTIVE
        self._task = asyncio.create_task(self._run_loop())  # overwrites handle; old loop may be alive
```
`pause()` only sets a flag; the loop can be parked in a 300s `asyncio.sleep`. resume-while-paused-mid-cycle creates a SECOND loop; the old task handle is overwritten so it can never be cancelled. Both loops mutate shared `_knowledge_graph` and call paid LLM completions. **Impact:** duplicated paid spend, racy KG corruption. **Fix:** `if self._task and not self._task.done(): return`; singleton loop; lock KG mutation.

**H5. Cognee `/extract` returns the entire shared FalkorDB graph (cross-tenant leak)**
`engine/src/knowledge/engine.py:180`
`get_extracted_graph` computes `namespaced_dataset` but uses it **only in log lines**; the FalkorDB adapter hardcodes `graph_name='cognee_graph'` and `get_graph_data()` runs `MATCH (n) RETURN ...` with no per-user predicate. Reachable via `POST /focuses/{id}/extract` (`investigate.rs:1901`). **Impact:** User A's `/extract` returns User B's entities, which A then persists into their own focus — leak *and* KG corruption. **Fix:** per-dataset FalkorDB graph name, or constrain the Cypher to the namespaced dataset.

**H6. Working Theories is a facade**
`engine/src/theory/routes.py:50,134,169`
`list_theories` returns `[]`; `create_theory` builds a `WorkingTheory` in memory and discards it; `update`/`compare` raise HTTP 501. The Rust proxy and rich `manager.py` logic are real, but there is no persistence store. **Impact:** a *core product pillar* ("multiple working theories"/War Room) is non-functional end-to-end — the UI presents it as working. **Fix:** add a Postgres theory repo (mirror inquiry/focus/kg repos); until then, don't present theories as functional.

**H7. Frontend KG/Evidence/Theory view layer calls dead `/api/graph/*` endpoints**
`crates/desktop/ui/src/lib/transport/http.ts:485`
`getWorkspaceGraph`, `getEntityDetail`, `getEntityRelationships`, `getEntityLifecycle`, graph-based `getWorkspaceTheories` all hit `/api/graph/*` — **zero matches** in `crates/api/src` or `engine/src`. Consumed by `EvidencePanel`, `TheoryManager`, `EntityRelationships`. **Impact:** these screens 404 / render empty — shipped-but-dead UI, a direct leftover of the removed query_router. Live KG is at `/api/v1/focuses/{id}/kg/*`. **Fix:** delete or repoint to the live endpoints.

**H8. KG persistence implemented twice (Rust `kg_repo.rs` + Python `kg_repo.py`) against the same tables with divergent logic**
`crates/api/src/repositories/kg_repo.rs:1`; `engine/src/repositories/kg_repo.py:2` (literally opens `# Ensure sync`)
Rust frontend CRUD applies Jaro-Winkler dedup (`create_node_dedup`); the Python engine path uses plain `upsert_node` with no dedup. Same logical entity is deduped or not depending on the writer. **Impact:** divergent merge/id semantics on shared tables; a `# Ensure sync` comment admits manual lockstep. **Fix:** make one service the system of record for KG writes; eliminate one repo.

**H9. Mock fact extractor wired into the production service path**
`crates/service/src/analysis.rs:132`
```rust
let extractor = MockFactExtractor::new();
```
`MockFactExtractor`'s own doc says "placeholder implementation for testing. Production use should replace this." `extract_svo` is naive whitespace splitting on ~14 hard-coded verbs. Exposed as a real Tauri command (`extract_facts`). **Impact:** real article fact extraction returns near-empty garbage; the KG/evidence layer built on it is hollow. **Fix:** replace with the LLM-backed extractor (`LlmDeFluffer` pattern already exists) or gate behind a dev flag.

**H10. Admin sync route fails OPEN when `API_KEYS` is unset**
`crates/api/src/admin_auth.rs:49`
```rust
} else {
    next.run(req).await   // no API keys configured => allow through
}
```
When a key header is present but `api_keys` is `None`, the request runs unauthenticated. `POST /sync` is mounted merged at root and triggers expensive Community Notes syncs. **Impact:** unauthenticated DoS/resource exhaustion whenever `API_KEYS` is empty. **Fix:** fail closed — reject when `api_keys` is `None`.

**H11. Server-wide LLM API key readable & writable by any authenticated user**
`crates/service/src/settings.rs:118`
```rust
api_key: settings.llm_api_key.clone(),   // full plaintext key returned
```
`GET /api/settings/llm` returns the plaintext provider key to any authenticated user. Settings are global (single JSON file), so any user can also overwrite the server-wide LLM endpoint+key. **Impact:** secret exfiltration + repointing all users' traffic to an attacker endpoint. **Fix:** never serialize `api_key`; expose `has_api_key` only; gate mutations to admin or scope per-user.

**H12. Unauthenticated GoTrue auth proxy is not rate-limited**
`crates/api/src/routes/mod.rs:35`
`rate_limit_middleware` is applied only to `/v1/search` and `/v1/notes`. `/auth/gotrue/{*path}` forwards login attempts to GoTrue with no throttle. **Impact:** password/OTP brute-force and proxy abuse. **Fix:** IP-based rate limiting on auth/token paths; allowlist proxied subpaths.

**H13. Core SSRF: every Rust fetcher fetches remote-supplied URLs with no allowlist, plus unbounded body reads**
`crates/core/src/ingestion/content_scraper.rs:59`, `feed_fetcher.rs:43-52`, `web_scrape_fetcher.rs:335`, `canonical_url.rs:42`, `discovery/feed_finder.rs:69`, `provenance/hunter.rs:248`
No scheme/host validation; `hunter.should_follow` blocks only social/ad hosts, not `127.0.0.1`/`169.254.x`/RFC1918, and follows links recursively. Bodies are read fully via `.bytes()`/`.text()` with no size cap (only a 30s timeout; reqwest auto-decompresses gzip → decompression bomb). URLs are attacker-controllable via RSS `<link>` and scraped `<a href>`. **Impact:** SSRF to cloud metadata / local Ollama (`11434`) / internal services, plus OOM via multi-GB or gzip-bomb responses run concurrently over `join_all`. **Fix:** shared URL guard (scheme + resolved-IP range checks, re-checked after redirects) before every fetch; stream bodies with a hard byte cap.

**H14. Prompt injection: scraped content injected verbatim into prompts told it is "ground truth"**
`engine/src/orchestrator/inquiry.py:206`; ground-truth framing at `inquiry.py:24`, `junior.py:100`, `orchestrator/agent.py:75`
```python
"content": f"Search results:\n{context}\n\nQuestion: {query}",
```
Attacker-controlled web snippets flow into prompts explicitly told the content is ground truth; in the researcher engine, extracted subject/predicate/object are written straight into the KG. **Impact:** a malicious page can inject instructions to exfiltrate context, poison the KG with fabricated triplets, or steer verdicts. **Fix:** wrap fetched content in explicitly-untrusted delimited blocks; stop calling it "ground truth"; injection-screen before KG-writing steps.

**H15. No global/per-user cost or concurrency ceiling on LLM fan-out**
`engine/src/orchestrator/investigation.py:114`
A single process-wide `InvestigationRunner()` serves every request with no `Semaphore`. Each investigation fans out up to 4 juniors × 8 tool calls × 3 cycles plus strong-model calls, with **zero token/cost accounting** anywhere. **Impact:** N concurrent/abusive clients → N× fan-out, unbounded provider spend. **Fix:** global (and per-user) concurrency semaphore + per-investigation token/cost budget through `llm_client.acomplete`.

**H16. Binary credential key committed to git**
`dolt/.beads-credential-key`
`git ls-files` returns it, `git check-ignore` does NOT ignore it (the `.gitignore` rule is bare `.beads-credential-key`, file is at `dolt/...`, committed before the rule), 32 bytes binary. **Impact:** anyone with repo/history access obtains the Dolt/beads credential; treat as compromised. **Fix:** rotate, `git rm --cached`, add the full path to `.gitignore`, purge from history.

**H17. Redis & FalkorDB run with no password and publish ports to all host interfaces**
`docker-compose.yml:33` (`6380:6379`), `:223` (`6381:6379`)
No `requirepass`/`REDIS_PASSWORD` anywhere; short host-port syntax binds `0.0.0.0`. FalkorDB holds the Cognee KG + vector evidence. **Impact:** on any host without an external firewall, both stores are reachable with full read/write/FLUSHALL and no creds. **Fix:** set a strong `requirepass`; bind to `127.0.0.1` or drop host mappings; pin digests, not `:latest`.

---

## 3. Architecture & Completeness

**The TypeDB→Cognee pivot (ADR-0014) was done well at the directory level** — `crates/typedb`, `cdc-worker`, `migrate`, `service/research`, `api/query_router`, `schemas/typedb` are all physically gone, and the Cognee engine is a real implementation against FalkorDB+LanceDB. **But the cut was incomplete and a second rot set in:**

- **Split-brain durable model (C1):** two Postgres tables (`focuses` TEXT id vs `workspaces` UUID id) both claim canonical; the engine bridges them with a naive `focus_id = workspace_id` that violates the FK. The single deepest architectural defect.
- **KG implemented twice (H8):** Rust `kg_repo.rs` (with dedup) and Python `kg_repo.py` (without), against the same tables, kept in "sync" by a comment.
- **Dead frontend KG/Evidence/Theory layer (H7):** still wired to TypeDB-era `/api/graph/*` endpoints and TypeDB-shaped types (`GraphMeta.graph_source: 'typedb'`, `EvidenceEntity`, `GraphSyncBanner` warning about CDC lag) that no longer exist on either backend.
- **Two competing Theory API surfaces:** live `/api/theories` proxy vs dead `/api/graph/.../theories`.

**Honest completeness per subsystem:**

| Subsystem | Est. | Notes |
|---|---|---|
| Inquiry (Perplexity-like search) | ~90% | Genuinely end-to-end |
| Razorpay payments | ~90% | Sound HMAC; missing webhook idempotency |
| JWT auth | ~90% | Solid; aud/iss not pinned |
| Research Focus / Postgres KG | ~80% | Works; dual-repo drift, no data-layer tenancy |
| Investigation Engine loop | ~75% | Runs & streams, but **persists nothing** (C1) |
| Cognee KG extraction | ~60% | Functional but cross-tenant leak (H5) |
| Working Theories | ~25% | Logic written; no persistence, 501s, list `[]` |

What's genuinely fine and should be said plainly: **no SQL injection** (asyncpg `$1`/`$2` and sqlx parameterization throughout both stacks), **correct Razorpay HMAC with constant-time compare**, **JWT alg pinned to HS256** (no alg-confusion), **JWT_SECRET required with no fallback**, **no hardcoded app API keys committed**, **`.env` correctly untracked**, **Svelte 5 runes used consistently** (no Svelte-4 anti-patterns), and the deterministic analysis/parsing code (`weak_signals`, `source_classifier`, `llm_defluffer` JSON extraction) is robust against malformed input.

---

## 4. Medium / Low (grouped)

**Medium — tenancy & data integrity:** Engine review/reject deletes KG nodes by id with no focus/user scoping (`activity.py:47` → `kg_repo.delete_node`, engine-internal only today); duplicate `delete_node` definitions in Python `kg_repo.py:159 & :337` (the unscoped one shadows the scoped one — breaks the engine DELETE route via `TypeError` and strips tenancy); `create_kg_edge_handler` verifies focus ownership but not that from/to nodes belong to the focus (cross-focus edge / node-existence oracle); extraction persists N nodes + M edges with **no transaction** (`investigate.rs:1942`); KG tables have no `user_id` column, isolation rests entirely on route-layer checks; `start_engine` omits the `X-User-Id` header siblings send (engine runs under `anonymous`).

**Medium — security hardening:** Razorpay webhook has no event-id idempotency ledger (`subscriptions.rs:276`); CORS unconditionally trusts `localhost` with `allow_credentials(true)` in prod (`config.rs:212`); all containers run as root (no `USER` in any Dockerfile); rate-limiter trusts client `X-Forwarded-For` and never evicts entries (`rate_limiter.rs:136,55`); internal DB/sqlx error strings leaked verbatim to clients (`error.rs:60`); JWT aud/iss not validated (`auth.rs:36`); Gemini API key in URL query string and logged at debug (`gemini.rs:43`); LLM key + GoTrue session (JWT+refresh) round-tripped to the webview / localStorage (amplifies C5); SSE auth token passed as URL query param (`api.ts:632`); no SSRF guard on `scrape_article`/`discover_feeds`/`extract_video_metadata` Tauri commands.

**Medium — completeness/stubs:** `extract_claims` tool always returns zero claims but emits `CLAIMS_EXTRACTED` (`extract_claims.py:32`); legacy workspace-detail endpoint always returns empty analysis/evidence/findings (`workspace.rs:156`); provenance has no persistence (GET always 404s); researcher engine silently runs with no persistence when DB pool is uninitialized (swallowed `except RuntimeError: pass`); INVESTIGATE_FURTHER is an unhandled no-op burning 3 strong-model calls per wasted cycle.

**Low:** auto-confirmed email signup default (`GOTRUE_MAILER_AUTOCONFIRM=true`); non-constant-time premium API-key compare; redundant `except (json.JSONDecodeError, Exception)` masking real bugs as parse noise; migrations run with no ledger/per-file transaction; HTTP client `.expect()` panics at construction; `filter_by_capability` is a silent stub returning `[]`; vestigial `typedb_subtype()` naming on the live label mapper; theory comparison/creation errors silently swallowed in UI; DB-init failure leaves `AppState` unmanaged.

**UNCERTAIN (verifier found the code real but the asserted exploit/example wrong):**
- **OAuth loopback callback** (`commands.rs:713`): emits attacker-controllable `oauth-callback` with no state/origin validation — but grep finds no listener for that event (frontend uses GoTrue exclusively). Remove-the-orphan, not active exploit. (Genuine low: the same handler's `&c[..8]` byte-slice panics on non-UTF-8-boundary input.)
- **`is_same_site` root-domain logic** (`web_scrape_fetcher.rs:300`): the headline example is wrong (`foo.com.au`/`bar.com.au` do NOT collapse), but a real bug exists for multi-part TLDs like `.org.uk`/`.ac.uk`. Low impact. Use a public-suffix list.

---

## 5. Top 10 Fixes Before Shipping (ranked)

1. **Fix the KG durable-object FK (C1).** The investigation engine persists nothing. Unify on one canonical table/id space. *Nothing else in the investigation tier matters until this works.*
2. **Add ownership scoping to every `/api/workspaces/*` and researcher-engine control route (C2, H1).** Thread `AuthUser`, scope by `user_id`. Cross-tenant read + destructive delete is the worst security defect.
3. **Sanitize all `{@html}` sinks + set a CSP + drop `withGlobalTauri` (C5).** DOMPurify, escape attribute interpolation, restrict shell permissions. Closes the desktop XSS→IPC chain.
4. **Authenticate the Python engine; stop defaulting `X-User-Id` to `anonymous` (C3, H2, H3).** Shared service token + enforce ownership in `proxy_focus_activity` and the in-memory result lookup.
5. **Add SSRF guards to ALL fetchers — engine (C4) and core (H13).** Shared resolve-and-reject-private-IP guard, re-checked after redirects; cap response body size.
6. **Scope the Cognee `/extract` read by dataset (H5).** Per-user FalkorDB graph name or namespaced Cypher.
7. **Stop returning the LLM API key to clients and gate settings mutation to admin (H11).** Expose `has_api_key` only.
8. **Rotate the committed Dolt credential key + password Redis/FalkorDB + bind to localhost (H16, H17).** Purge the key from history; set `requirepass`; drop public port mappings.
9. **Replace the mock fact extractor and fix the resume() double-loop (H9, H4).** Wire the real LLM extractor; make the research loop a singleton. Add a global LLM concurrency/cost ceiling (H15).
10. **Resolve the TypeDB-pivot rot (H7, H8, H6).** Delete dead `/api/graph/*` frontend, collapse to one KG repo, and either implement or hide Working Theories. Fail closed on the admin sync route (H10) and rate-limit the auth proxy (H12).
