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
    strong_model: str = "anthropic/claude-sonnet-4-20250514"   # assistant, synthesizer, critic

    # Investigation limits
    max_gather_cycles: int = 3
    max_parallel_juniors: int = 4
    junior_tool_budget: int = 8

    model_config = {"env_prefix": "VERACITY_"}


settings = Settings()
