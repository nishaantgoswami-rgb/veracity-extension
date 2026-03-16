"""Registry for active ResearcherEngine instances."""
from typing import Dict
from .researcher_engine import ResearcherEngine, EngineState


class EngineRegistry:
    """Singleton registry tracking all active researcher engines."""

    _engines: Dict[str, ResearcherEngine] = {}

    @classmethod
    def start(cls, workspace_id: str, initial_kg: dict | None = None,
              initial_model: dict | None = None, poll_interval: int = 300) -> ResearcherEngine:
        """Start a new engine for a workspace."""
        if workspace_id in cls._engines:
            existing = cls._engines[workspace_id]
            if existing.state == EngineState.ACTIVE:
                return existing  # Already running
            # Stopped/paused -- create new
        engine = ResearcherEngine(workspace_id, poll_interval)
        engine.start(initial_kg, initial_model)
        cls._engines[workspace_id] = engine
        return engine

    @classmethod
    def get(cls, workspace_id: str) -> ResearcherEngine | None:
        return cls._engines.get(workspace_id)

    @classmethod
    def pause(cls, workspace_id: str) -> bool:
        engine = cls._engines.get(workspace_id)
        if engine:
            engine.pause()
            return True
        return False

    @classmethod
    def resume(cls, workspace_id: str) -> bool:
        engine = cls._engines.get(workspace_id)
        if engine:
            engine.resume()
            return True
        return False

    @classmethod
    def stop(cls, workspace_id: str) -> bool:
        engine = cls._engines.get(workspace_id)
        if engine:
            engine.stop()
            del cls._engines[workspace_id]
            return True
        return False
    
    @classmethod
    def list_engines(cls) -> dict:
        """List all active engines and their states."""
        return {
            ws_id: {
                "state": engine.state.value,
                "cycle_count": engine._cycle_count,
            }
            for ws_id, engine in cls._engines.items()
        }
