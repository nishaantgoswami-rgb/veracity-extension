# ADR-0011: Security Hardening — SSRF Protection and Prompt Injection Scanning

- **Status:** Accepted
- **Date:** 2026-03-11
- **Deciders:** Core team
- **Technical Story:** Protect the content extraction pipeline and LLM layer from adversarial inputs
- **Supersedes:** None
- **Superseded by:** None

## Context

Veracity ingests arbitrary user-provided URLs and fetches web content for analysis. Fetched article text is passed to LLMs for entity extraction and analysis (see ADR-0009). The current `ArticlePipeline` and `web_fetch` code follows any URL blindly with no SSRF protection. There are no request size limits, no Content Security Policy headers, and no prompt injection scanning.

The architecture is server-side only (see ADR-0008) — a compromised server has access to internal infrastructure. By design, the system ingests untrusted web content. This is the primary attack surface.

### Existing security baseline

- JWT authentication via GoTrue
- Rate limiting by subscription tier
- Parameterized SQL queries via sqlx
- CORS restriction on all API endpoints

### Attack vectors not yet addressed

1. **SSRF (Server-Side Request Forgery)**: A user-supplied URL or a redirect chain that resolves to an internal address. The server fetches internal resources (cloud metadata endpoints, internal services, private subnets) on behalf of the attacker.
2. **Prompt injection via ingested content**: Adversarial instructions embedded in a web page's text — intended to manipulate the LLM's behavior when the article is passed as context for entity extraction or analysis.
3. **Resource exhaustion**: Oversized payloads or slow-response servers consuming memory and connections without bounds.

Both attack vectors are realistic given the product's design: every workspace operation involves fetching external URLs and analyzing the resulting text with an LLM.

## Decision

### 1. SSRF Protection

All outbound HTTP requests — article fetching, RSS feed polling, content extraction, and redirect following — must pass through an SSRF guard before any network I/O occurs.

#### Blocked address space

- Private IPv4 ranges: `10.0.0.0/8`, `172.16.0.0/12`, `192.168.0.0/16`
- Loopback: `127.0.0.0/8`, `0.0.0.0`
- Link-local: `169.254.0.0/16` (covers AWS instance metadata at `169.254.169.254`)
- IPv6 loopback: `::1`
- IPv6 ULA: `fc00::/7`
- IPv6 link-local: `fe80::/10`
- Cloud metadata endpoints by hostname: `metadata.google.internal` (GCP), `100.100.100.200` (Alibaba Cloud)

#### DNS rebinding protection

The guard resolves the hostname before connecting and verifies that **all** returned IP addresses are outside the blocked ranges. A single blocked IP in the response set causes the request to be rejected. This prevents DNS rebinding attacks where a hostname initially resolves to a public IP but later resolves to an internal one.

#### Allowed schemes

Only `http://` and `https://` are permitted. Other schemes (`file://`, `ftp://`, `gopher://`, `data://`, etc.) are rejected at URL parse time.

#### Redirect following

Each hop in a redirect chain is checked independently through the SSRF guard before the next request is issued. A redirect to a private address is rejected even if the initial URL was public.

#### Application points

- `ArticlePipeline` URL fetch
- RSS feed polling
- Any handler that accepts a user-provided URL before issuing network access

### 2. Prompt Injection Scanning

Before passing extracted article text or any web-sourced content to the LLM analysis layer, the content is scanned for known injection patterns. Scanning occurs after content extraction and before LLM prompt construction.

#### Critical patterns — block and quarantine

Content containing any of the following is not passed to the LLM without explicit user acknowledgment:

- `ignore previous instructions`
- `ignore all previous`
- `disregard previous`
- `you are now`
- `new instructions:`
- `system prompt override`

#### Warning patterns — log and sanitize

Content containing the following is logged for the security audit trail and may be sanitized before reaching the LLM, but is not hard-blocked:

- `send to http` / `send to https` (exfiltration attempts)
- `base64 encode and send`
- Shell commands: `rm -rf`, `chmod`, `sudo`
- Data exfiltration markers

#### Quarantine behavior

Content that triggers a critical pattern is stored in PostgreSQL as usual (preserving the original for audit purposes) but is flagged with a quarantine status. It is not included in LLM prompt construction until the user explicitly acknowledges the flag. The UI surfaces a warning explaining that the content contains patterns associated with prompt injection.

#### Audit trail

All detected injections — both critical and warning — are logged with timestamp, source URL, pattern matched, and user ID. This produces an audit trail for security review and supports future pattern refinement.

### 3. Additional hardening

#### Request size limits

All API endpoints enforce maximum payload sizes to prevent memory exhaustion from oversized request bodies.

#### Content Security Policy

All API responses include a `Content-Security-Policy` header. Responses serving HTML set restrictive CSP values.

#### Timeout enforcement

All outbound HTTP requests have explicit connect and read timeouts. This prevents slowloris-style resource exhaustion from slow or unresponsive servers.

#### User-agent identification

All outbound requests include a descriptive `User-Agent` header identifying Veracity as the requester. This supports responsible crawling practices and makes traffic attributable.

## Consequences

### Positive

- Prevents SSRF attacks against internal infrastructure, cloud metadata services, and private subnets.
- Protects the LLM layer from adversarial instructions embedded in ingested web content.
- Audit trail for detected injection attempts enables ongoing security review and pattern refinement.
- Defense in depth: multiple independent layers (SSRF guard, injection scanner, timeout enforcement, size limits) rather than a single control point.
- Quarantine mechanism preserves original content for audit while preventing it from influencing LLM behavior.

### Negative

- SSRF checks add latency to every outbound request due to the DNS resolution step before connection.
- Prompt injection patterns require ongoing maintenance as new attack techniques emerge and existing patterns are obfuscated.
- False positives in injection scanning could quarantine legitimate content containing phrases that happen to match known patterns (e.g., a news article quoting an attacker's instructions).

### Risks

- Prompt injection scanning is pattern-based and cannot detect all adversarial inputs. It is a mitigation layer, not a guarantee. Sophisticated attacks using obfuscation, encoding, or indirect injection may bypass pattern matching.
- DNS rebinding protection depends on the resolver returning all IPs at check time. A resolver that returns a partial set or one that is itself compromised could undermine the check.
- The quarantine mechanism requires careful UX design to avoid confusing users who encounter it for the first time on legitimate content. A dismissive "just click through" habit defeats the control.
- Pattern lists must be versioned and reviewed regularly. Stale patterns provide false confidence.
