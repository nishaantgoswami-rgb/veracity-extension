"""C3 (Veracity-mi20): prove the engine's service-token auth gate.

authorize_request is the single chokepoint the HTTP middleware calls for every request.
Pure function -> no app/cognee/DB needed.
"""
from src.auth import authorize_request

TOKEN = "s3cret-gateway-token"


def test_public_paths_need_no_auth() -> None:
    for path in ["/", "/health", "/docs", "/openapi.json", "/redoc"]:
        assert authorize_request(path, None, None, TOKEN) is None


def test_non_api_paths_are_open() -> None:
    assert authorize_request("/metrics", None, None, TOKEN) is None


def test_fails_closed_when_token_unconfigured() -> None:
    # No token configured -> reject API requests rather than silently allowing.
    verdict = authorize_request("/api/v1/focuses", f"Bearer {TOKEN}", "u1", "")
    assert verdict == (503, "engine service token not configured")


def test_missing_authorization_is_401() -> None:
    verdict = authorize_request("/api/v1/focuses", None, "u1", TOKEN)
    assert verdict is not None and verdict[0] == 401


def test_wrong_token_is_401() -> None:
    verdict = authorize_request("/api/v1/focuses", "Bearer wrong", "u1", TOKEN)
    assert verdict is not None and verdict[0] == 401


def test_non_bearer_scheme_is_401() -> None:
    verdict = authorize_request("/api/v1/focuses", TOKEN, "u1", TOKEN)  # no "Bearer " prefix
    assert verdict is not None and verdict[0] == 401


def test_valid_token_but_missing_user_is_401() -> None:
    verdict = authorize_request("/api/v1/focuses", f"Bearer {TOKEN}", None, TOKEN)
    assert verdict == (401, "missing or anonymous X-User-Id")


def test_valid_token_but_anonymous_user_is_401() -> None:
    verdict = authorize_request("/api/v1/focuses", f"Bearer {TOKEN}", "anonymous", TOKEN)
    assert verdict == (401, "missing or anonymous X-User-Id")


def test_valid_token_and_real_user_is_allowed() -> None:
    assert authorize_request("/api/v1/focuses", f"Bearer {TOKEN}", "user-123", TOKEN) is None


def test_bearer_scheme_is_case_insensitive() -> None:
    assert authorize_request("/api/v1/x", f"bearer {TOKEN}", "u1", TOKEN) is None


# ── Integration: exercise the real middleware wired into the FastAPI app ──
import pytest  # noqa: E402

try:
    from fastapi.testclient import TestClient

    from src import config as _config
    from src import main as _main

    _APP_IMPORT_ERROR = None
except Exception as exc:  # noqa: BLE001 - env-dependent (e.g. broken cognee dep)
    _APP_IMPORT_ERROR = exc

_requires_app = pytest.mark.skipif(
    _APP_IMPORT_ERROR is not None,
    reason=f"src.main un-importable in this env: {_APP_IMPORT_ERROR}",
)


@_requires_app
def test_middleware_enforces_token_and_user(monkeypatch) -> None:
    monkeypatch.delenv("VERACITY_POSTGRES_URL", raising=False)
    with TestClient(_main.app) as client:
        assert client.get("/health").status_code == 200  # public

        _config.settings.engine_service_token = ""  # unconfigured -> fail closed
        assert client.get("/api/v1/focuses", headers={"X-User-Id": "u1"}).status_code == 503

        _config.settings.engine_service_token = "T"
        h = {"X-User-Id": "u1"}
        assert client.get("/api/v1/focuses", headers=h).status_code == 401  # no Authorization
        assert (
            client.get("/api/v1/focuses", headers={**h, "Authorization": "Bearer X"}).status_code
            == 401
        )  # wrong token
        assert (
            client.get(
                "/api/v1/focuses",
                headers={"Authorization": "Bearer T", "X-User-Id": "anonymous"},
            ).status_code
            == 401
        )  # anonymous user
        # valid token + real user clears the middleware (status is not an auth rejection)
        ok = client.get("/api/v1/focuses", headers={"Authorization": "Bearer T", "X-User-Id": "u1"})
        assert ok.status_code not in (401, 503)
