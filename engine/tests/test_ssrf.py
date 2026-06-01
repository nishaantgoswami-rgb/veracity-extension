"""C4 (Veracity-nbcn): prove the SSRF guard blocks internal/metadata targets and
re-validates redirects."""
import httpx
import pytest

from src.ssrf import SsrfError, safe_get, validate_url

PUBLIC_IP = "93.184.216.34"  # public literal — no DNS needed in tests


@pytest.mark.parametrize(
    "url",
    [
        "http://169.254.169.254/latest/meta-data/",  # cloud metadata (link-local)
        "http://127.0.0.1/secret",  # loopback
        "http://[::1]/secret",  # IPv6 loopback
        "http://10.0.0.5/",  # RFC1918
        "http://192.168.1.1/",  # RFC1918
        "http://172.16.5.5/",  # RFC1918
        "http://0.0.0.0/",  # unspecified
        "http://[::ffff:127.0.0.1]/",  # IPv4-mapped IPv6 loopback bypass attempt
        "http://localhost/",  # resolves to loopback
    ],
)
@pytest.mark.asyncio
async def test_blocks_internal_and_metadata_targets(url: str) -> None:
    with pytest.raises(SsrfError):
        await validate_url(url)


@pytest.mark.parametrize("url", ["ftp://example.com/", "file:///etc/passwd", "gopher://x/"])
@pytest.mark.asyncio
async def test_blocks_non_http_schemes(url: str) -> None:
    with pytest.raises(SsrfError):
        await validate_url(url)


@pytest.mark.asyncio
async def test_rejects_url_without_host() -> None:
    with pytest.raises(SsrfError):
        await validate_url("http:///nohost")


@pytest.mark.asyncio
async def test_allows_public_address() -> None:
    await validate_url(f"http://{PUBLIC_IP}/article")  # must not raise


def _client(handler) -> httpx.AsyncClient:
    return httpx.AsyncClient(transport=httpx.MockTransport(handler))


@pytest.mark.asyncio
async def test_safe_get_blocks_initial_private_url() -> None:
    async with _client(lambda req: httpx.Response(200, text="x")) as client:
        with pytest.raises(SsrfError):
            await safe_get(client, "http://127.0.0.1/")


@pytest.mark.asyncio
async def test_safe_get_blocks_redirect_into_internal_network() -> None:
    # A public URL 302-redirects to the metadata endpoint — must be blocked on the hop.
    def handler(request: httpx.Request) -> httpx.Response:
        if request.url.host == PUBLIC_IP:
            return httpx.Response(302, headers={"location": "http://169.254.169.254/"})
        return httpx.Response(200, text="LEAKED")

    async with _client(handler) as client:
        with pytest.raises(SsrfError):
            await safe_get(client, f"http://{PUBLIC_IP}/start")


@pytest.mark.asyncio
async def test_safe_get_returns_response_for_public_url() -> None:
    async with _client(lambda req: httpx.Response(200, text="ok")) as client:
        resp = await safe_get(client, f"http://{PUBLIC_IP}/article")
        assert resp.status_code == 200 and resp.text == "ok"


@pytest.mark.asyncio
async def test_safe_get_caps_redirect_chains() -> None:
    # Endless public self-redirect must terminate with SsrfError, not loop forever.
    def handler(request: httpx.Request) -> httpx.Response:
        return httpx.Response(302, headers={"location": f"http://{PUBLIC_IP}/next"})

    async with _client(handler) as client:
        with pytest.raises(SsrfError):
            await safe_get(client, f"http://{PUBLIC_IP}/start", max_redirects=3)
