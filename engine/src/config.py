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

    model_config = {"env_prefix": "VERACITY_"}


settings = Settings()
