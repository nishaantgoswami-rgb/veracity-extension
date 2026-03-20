"""Configuration loaded from environment variables."""
from pydantic_settings import BaseSettings


class Settings(BaseSettings):
    """Application settings from environment."""

    # Server
    host: str = "0.0.0.0"
    port: int = 8000

    # Database URLs
    postgres_url: str = ""
    falkordb_host: str = "localhost"
    falkordb_port: int = 6379
    lancedb_path: str = "/app/data/lancedb"

    # LLM — API keys read from env by LiteLLM (e.g. MINIMAX_API_KEY)
    llm_model: str = "minimax/MiniMax-M2.5-highspeed"

    # Two-tier model config
    fast_model: str = "minimax/MiniMax-M2.5-highspeed"      # juniors
    strong_model: str = "gemini/gemini-3.1-pro-preview"   # assistant, synthesizer, critic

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
