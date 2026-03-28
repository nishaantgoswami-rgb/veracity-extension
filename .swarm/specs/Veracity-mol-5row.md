# config.py — Multi-model config + investigation limits

## Bead: Veracity-mol-5row

## What to Build

Add new fields to `Settings` class in `engine/src/config.py`.

## Current file (for reference):

```python
class Settings(BaseSettings):
    host: str = "0.0.0.0"
    port: int = 8000
    postgres_url: str = ""
    falkordb_host: str = "localhost"
    falkordb_port: int = 6379
    lancedb_path: str = "/app/data/lancedb"
    llm_model: str = "minimax/MiniMax-M2.5-highspeed"
    model_config = {"env_prefix": "VERACITY_"}
```

## Add these fields (before model_config):

```python
    # Two-tier model config
    fast_model: str = "minimax/MiniMax-M2.5-highspeed"
    strong_model: str = "anthropic/claude-sonnet-4-20250514"

    # Investigation limits
    max_gather_cycles: int = 3
    max_parallel_juniors: int = 4
    junior_tool_budget: int = 8
```

Keep `llm_model` as-is for backward compatibility (v1 agent.py still uses it).

That's it — ~6 lines added.
