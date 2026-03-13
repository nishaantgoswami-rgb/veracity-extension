"""Configuration loaded from environment variables."""
from pydantic_settings import BaseSettings


class Settings(BaseSettings):
    """Application settings from environment."""

    # Server
    host: str = "0.0.0.0"
    port: int = 8000

    # Database URLs (populated later by Veracity-2x7.3)
    postgres_url: str = ""
    neo4j_url: str = ""
    neo4j_user: str = "neo4j"
    neo4j_password: str = ""
    lancedb_path: str = "/app/data/lancedb"

    # LLM (populated later by Veracity-9vp)
    llm_api_key: str = ""
    llm_model: str = "gpt-4o-mini"

    model_config = {"env_prefix": "VERACITY_"}


settings = Settings()
