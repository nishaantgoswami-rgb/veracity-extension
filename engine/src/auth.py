"""Service-to-service authentication for the investigation engine.

The engine is called only by the trusted Rust API gateway over the internal network.
Before this, it had NO authentication and derived tenant identity from a spoofable
`X-User-Id` header that defaulted to "anonymous" — anything able to reach the engine
(a compromised sibling container, or via SSRF) could read/write any tenant's data.

This module enforces a shared service token on every `/api/*` request and rejects
missing/anonymous user ids. The logic is a pure function so it can be unit-tested
without standing up the full app. (C3 / Veracity-mi20)
"""
import hmac

# Endpoints that must remain reachable without auth (health checks, API docs).
PUBLIC_PATHS = frozenset({"/", "/health", "/docs", "/redoc", "/openapi.json"})


def authorize_request(
    path: str,
    authorization: str | None,
    x_user_id: str | None,
    expected_token: str,
) -> tuple[int, str] | None:
    """Authorize an incoming request.

    Returns ``None`` when the request is allowed, or ``(status_code, detail)`` when it
    must be rejected.

    Rules:
    - Public/observability paths and any non-``/api/`` path are allowed.
    - If no service token is configured, fail CLOSED (503) — never silently allow.
    - Require ``Authorization: Bearer <token>`` matching the configured token
      (constant-time comparison).
    - Require a non-empty, non-"anonymous" ``X-User-Id``.
    """
    if path in PUBLIC_PATHS or not path.startswith("/api/"):
        return None

    if not expected_token:
        return (503, "engine service token not configured")

    auth = authorization or ""
    provided = auth[7:] if auth[:7].lower() == "bearer " else ""
    if not provided or not hmac.compare_digest(provided, expected_token):
        return (401, "invalid or missing service token")

    user_id = (x_user_id or "").strip()
    if not user_id or user_id == "anonymous":
        return (401, "missing or anonymous X-User-Id")

    return None
