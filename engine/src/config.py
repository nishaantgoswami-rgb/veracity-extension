"""Configuration loaded from environment variables."""
from pydantic_settings import BaseSettings


class Settings(BaseSettings):
    """Application settings from environment."""

    # Server
    host: str = "0.0.0.0"
    port: int = 8000

    # Service authentication — shared secret the Rust API gateway must present as
    # `Authorization: Bearer <token>` on every /api/* call. When unset the engine
    # fails closed (rejects API requests). Read from VERACITY_ENGINE_SERVICE_TOKEN. (C3)
    engine_service_token: str = ""

    # Database URLs
    postgres_url: str = ""
    falkordb_host: str = "localhost"
    falkordb_port: int = 6379
    lancedb_path: str = "/app/data/lancedb"

    # LLM — API keys read from env (MINIMAX_API_KEY, ANTHROPIC_API_KEY)
    llm_model: str = "MiniMax-M2.7-highspeed"

    # Two-tier model config
    fast_model: str = "MiniMax-M2.7-highspeed"      # juniors
    strong_model: str = "claude-sonnet-4-20250514"   # assistant, synthesizer, critic

    # Investigation limits
    max_gather_cycles: int = 3
    max_parallel_juniors: int = 4
    junior_tool_budget: int = 8

    # Researcher Engine
    researcher_poll_interval: int = 300     # seconds between cycles (5 min)
    researcher_max_cycles: int = 100        # stop after N cycles
    researcher_max_gaps_per_cycle: int = 3  # max gaps to research per cycle

    # Search Provider Chain
    # Comma-separated list of search providers to use in order of preference.
    # Available providers: searxng, serper, brave
    # Example: "serper,brave,searxng"
    search_providers: str = "searxng"

    # Search Cache
    # TTL in seconds for cached search results (default: 300 = 5 minutes)
    search_cache_ttl_seconds: int = 300

    model_config = {"env_prefix": "VERACITY_"}


settings = Settings()
