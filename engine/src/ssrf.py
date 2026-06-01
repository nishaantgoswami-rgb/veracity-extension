"""SSRF protection for server-side fetches of untrusted URLs.

The engine fetches URLs that originate from untrusted sources — citation/source refs
supplied via the API, and links extracted from scraped web pages (followed recursively
by the provenance tracer). Without validation an attacker can point those at internal
services or the cloud metadata endpoint (169.254.169.254) and exfiltrate the response.

`validate_url` rejects non-http(s) schemes and any host that resolves to a non-public
address. `safe_get` performs the fetch with redirects disabled and re-validates every
redirect hop, so a public URL cannot 30x-redirect into the internal network.
(C4 / Veracity-nbcn)
"""
import asyncio
import ipaddress
import socket
from urllib.parse import urljoin, urlsplit

import httpx

_ALLOWED_SCHEMES = frozenset({"http", "https"})

IpAddress = ipaddress.IPv4Address | ipaddress.IPv6Address


class SsrfError(ValueError):
    """Raised when a URL targets a disallowed scheme or a non-public address."""


def _ip_is_blocked(ip: IpAddress) -> bool:
    """True if the address is not a routable public address.

    Covers loopback (127/8, ::1), private RFC1918, link-local (169.254/16 — includes the
    cloud metadata IP 169.254.169.254), multicast, reserved, and unspecified ranges.
    """
    # Normalize IPv4-mapped IPv6 (::ffff:a.b.c.d) so an attacker can't bypass via IPv6.
    if isinstance(ip, ipaddress.IPv6Address) and ip.ipv4_mapped is not None:
        ip = ip.ipv4_mapped
    return (
        ip.is_private
        or ip.is_loopback
        or ip.is_link_local
        or ip.is_multicast
        or ip.is_reserved
        or ip.is_unspecified
    )


async def _resolve_ips(host: str) -> list[IpAddress]:
    """Resolve a host to all of its IP addresses (async, non-blocking)."""
    # Literal IP — no DNS needed.
    try:
        return [ipaddress.ip_address(host)]
    except ValueError:
        pass

    loop = asyncio.get_running_loop()
    try:
        infos = await loop.getaddrinfo(host, None, type=socket.SOCK_STREAM)
    except socket.gaierror as exc:
        raise SsrfError(f"cannot resolve host {host!r}: {exc}") from exc

    ips: list[IpAddress] = []
    for info in infos:
        try:
            ips.append(ipaddress.ip_address(info[4][0]))
        except ValueError:
            continue
    if not ips:
        raise SsrfError(f"no usable addresses resolved for host {host!r}")
    return ips


async def validate_url(url: str) -> None:
    """Raise SsrfError unless `url` is an http(s) URL targeting only public addresses."""
    parts = urlsplit(url)
    if parts.scheme.lower() not in _ALLOWED_SCHEMES:
        raise SsrfError(f"scheme {parts.scheme!r} is not allowed (only http/https)")
    host = parts.hostname
    if not host:
        raise SsrfError(f"URL has no host: {url!r}")
    # Reject if ANY resolved address is non-public (defends against split-horizon DNS).
    for ip in await _resolve_ips(host):
        if _ip_is_blocked(ip):
            raise SsrfError(f"host {host!r} resolves to non-public address {ip}")


async def safe_get(
    client: httpx.AsyncClient,
    url: str,
    *,
    max_redirects: int = 5,
    **kwargs: object,
) -> httpx.Response:
    """GET `url` with SSRF validation, manually following + re-validating redirects.

    Each hop (including the initial URL and every redirect target) is validated before
    the request is made, so a benign-looking public URL cannot redirect into the
    internal network. Raises SsrfError on a disallowed target or too many redirects.
    """
    current = url
    for _ in range(max_redirects + 1):
        await validate_url(current)
        resp = await client.get(current, follow_redirects=False, **kwargs)  # type: ignore[arg-type]
        if resp.is_redirect:
            location = resp.headers.get("location", "")
            await resp.aclose()
            if not location:
                return resp
            current = urljoin(str(resp.request.url), location)
            continue
        return resp
    raise SsrfError(f"exceeded {max_redirects} redirects starting from {url!r}")
