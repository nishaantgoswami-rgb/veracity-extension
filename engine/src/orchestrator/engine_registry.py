"""Registry for active ResearcherEngine instances."""

from .researcher_engine import EngineState, ResearcherEngine


class EngineRegistry:
    """Singleton registry tracking all active researcher engines."""

    _engines: dict[str, ResearcherEngine] = {}

    @classmethod
    def start(cls, workspace_id: str, initial_kg: dict | None = None,
              initial_model: dict | None = None, poll_interval: int = 300,
              kg_repo=None, focus_id: str | None = None,
              user_id: str = "anonymous",
              initial_query: str | None = None,
              initial_sources: list[str] | None = None) -> ResearcherEngine:
        """Start a new engine for a workspace.
        
        Args:
            workspace_id: Canonical workspace identifier
            initial_kg: Optional initial knowledge graph seed
            initial_model: Optional initial working model seed
            poll_interval: Seconds between investigation cycles
            kg_repo: Optional KG repository for persistence
            focus_id: Focus area identifier
            user_id: User identifier
            initial_query: Optional query/focus statement from promotion seed
            initial_sources: Optional list of source URLs from promotion seed
        """
        if workspace_id in cls._engines:
            existing = cls._engines[workspace_id]
            if existing.state == EngineState.ACTIVE:
                return existing  # Already running
            # Stopped/paused -- create new
        engine = ResearcherEngine(
            workspace_id, poll_interval, kg_repo=kg_repo,
            focus_id=focus_id, user_id=user_id,
        )
        engine.start(initial_kg, initial_model, initial_query, initial_sources)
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
