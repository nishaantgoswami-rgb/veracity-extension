"""Knowledge Graph repository — asyncpg persistence for KG nodes and edges."""
# Ensure sync
import json
import time
import uuid
from typing import Any

import asyncpg


class KgRepository:
    """Postgres-backed KG storage. All queries scoped by focus_id."""

    def __init__(self, pool: asyncpg.Pool) -> None:
        self._pool = pool

    @staticmethod
    def _generate_node_id() -> str:
        return f"kgn_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    @staticmethod
    def _generate_edge_id() -> str:
        return f"kge_{int(time.time())}_{uuid.uuid4().hex[:6]}"

    @staticmethod
    def _parse_row(row: asyncpg.Record) -> dict[str, Any]:
        """Convert asyncpg Record to dict, parsing JSONB bytes if needed."""
        result = dict(row)
        if isinstance(result.get("metadata"), bytes):
            result["metadata"] = json.loads(result["metadata"])
        if isinstance(result.get("detail"), bytes):
            result["detail"] = json.loads(result["detail"])
        return result

    # ── Nodes ──

    async def create_node(
        self,
        focus_id: str,
        label: str,
        node_type: str,
        display_name: str | None = None,
        confidence_score: float = 0.5,
        confidence_level: str = "low",
        provenance_type: str = "engine",
        provenance_id: str | None = None,
        metadata: dict[str, Any] | None = None,
    ) -> dict[str, Any]:
        """INSERT new kg_node. Returns the created node as a dict."""
        node_id = self._generate_node_id()
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                """
                INSERT INTO kg_nodes (
                    id, focus_id, label, node_type, display_name,
                    confidence_score, confidence_level,
                    provenance_type, provenance_id, metadata
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
                RETURNING *
                """,
                node_id,
                focus_id,
                label,
                node_type,
                display_name,
                confidence_score,
                confidence_level,
                provenance_type,
                provenance_id,
                json.dumps(metadata or {}),
            )
            return self._parse_row(row)

    async def get_node(self, node_id: str, focus_id: str) -> dict[str, Any] | None:
        """SELECT node WHERE id=$1 AND focus_id=$2."""
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                "SELECT * FROM kg_nodes WHERE id = $1 AND focus_id = $2",
                node_id,
                focus_id,
            )
            if row is None:
                return None
            return self._parse_row(row)

    async def list_nodes_by_focus(
        self,
        focus_id: str,
        node_type: str | None = None,
        limit: int = 100,
        offset: int = 0,
    ) -> list[dict[str, Any]]:
        """SELECT nodes for a focus, optionally filtered by node_type."""
        async with self._pool.acquire() as conn:
            if node_type is not None:
                rows = await conn.fetch(
                    """
                    SELECT * FROM kg_nodes
                    WHERE focus_id = $1 AND node_type = $2
                    ORDER BY created_at DESC
                    LIMIT $3 OFFSET $4
                    """,
                    focus_id,
                    node_type,
                    limit,
                    offset,
                )
            else:
                rows = await conn.fetch(
                    """
                    SELECT * FROM kg_nodes
                    WHERE focus_id = $1
                    ORDER BY created_at DESC
                    LIMIT $2 OFFSET $3
                    """,
                    focus_id,
                    limit,
                    offset,
                )
            return [self._parse_row(row) for row in rows]

    async def update_node(
        self,
        node_id: str,
        focus_id: str,
        label: str | None = None,
        display_name: str | None = None,
        confidence_score: float | None = None,
        confidence_level: str | None = None,
        metadata: dict[str, Any] | None = None,
    ) -> dict[str, Any] | None:
        """UPDATE node fields. Returns updated node or None if not found."""
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                """
                UPDATE kg_nodes
                SET label = COALESCE($3, label),
                    display_name = COALESCE($4, display_name),
                    confidence_score = COALESCE($5, confidence_score),
                    confidence_level = COALESCE($6, confidence_level),
                    metadata = COALESCE($7, metadata),
                    updated_at = NOW()
                WHERE id = $1 AND focus_id = $2
                RETURNING *
                """,
                node_id,
                focus_id,
                label,
                display_name,
                confidence_score,
                confidence_level,
                json.dumps(metadata) if metadata is not None else None,
            )
            if row is None:
                return None
            return self._parse_row(row)

    async def delete_node(self, node_id: str, focus_id: str) -> bool:
        """DELETE node and its edges (CASCADE). Returns True if deleted."""
        async with self._pool.acquire() as conn:
            result = await conn.execute(
                "DELETE FROM kg_nodes WHERE id = $1 AND focus_id = $2",
                node_id,
                focus_id,
            )
            return result != "DELETE 0"

    # ── Edges ──

    async def create_edge(
        self,
        focus_id: str,
        from_node_id: str,
        to_node_id: str,
        relationship_type: str,
        label: str | None = None,
        confidence_score: float = 0.5,
        provenance_type: str = "engine",
        provenance_id: str | None = None,
    ) -> dict[str, Any]:
        """INSERT new kg_edge. Returns the created edge as a dict."""
        edge_id = self._generate_edge_id()
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                """
                INSERT INTO kg_edges (
                    id, focus_id, from_node_id, to_node_id,
                    relationship_type, label,
                    confidence_score, provenance_type, provenance_id
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                RETURNING *
                """,
                edge_id,
                focus_id,
                from_node_id,
                to_node_id,
                relationship_type,
                label,
                confidence_score,
                provenance_type,
                provenance_id,
            )
            return dict(row)

    async def get_edge(self, edge_id: str, focus_id: str) -> dict[str, Any] | None:
        """SELECT edge WHERE id=$1 AND focus_id=$2."""
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                "SELECT * FROM kg_edges WHERE id = $1 AND focus_id = $2",
                edge_id,
                focus_id,
            )
            if row is None:
                return None
            return dict(row)

    async def list_edges_by_focus(
        self, focus_id: str, limit: int = 500, offset: int = 0
    ) -> list[dict[str, Any]]:
        """SELECT all edges for a focus."""
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT * FROM kg_edges
                WHERE focus_id = $1
                ORDER BY created_at DESC
                LIMIT $2 OFFSET $3
                """,
                focus_id,
                limit,
                offset,
            )
            return [dict(row) for row in rows]

    async def delete_edge(self, edge_id: str, focus_id: str) -> bool:
        """DELETE edge. Returns True if deleted."""
        async with self._pool.acquire() as conn:
            result = await conn.execute(
                "DELETE FROM kg_edges WHERE id = $1 AND focus_id = $2",
                edge_id,
                focus_id,
            )
            return result != "DELETE 0"

    # ── Activity log ──

    async def log_activity(
        self,
        focus_id: str,
        kind: str,
        message: str,
        detail: dict[str, Any] | None = None,
        node_ids: list[str] | None = None,
    ) -> dict[str, Any]:
        """INSERT into engine_activity_log. Returns the created row."""
        activity_id = f"act_{int(time.time())}_{uuid.uuid4().hex[:6]}"
        async with self._pool.acquire() as conn:
            row = await conn.fetchrow(
                """
                INSERT INTO engine_activity_log (id, focus_id, activity_kind, message, detail, node_ids)
                VALUES ($1, $2, $3, $4, $5, $6)
                RETURNING *
                """,
                activity_id,
                focus_id,
                kind,
                message,
                json.dumps(detail) if detail is not None else None,
                node_ids or [],
            )
            result = dict(row)
            if isinstance(result.get("detail"), bytes):
                result["detail"] = json.loads(result["detail"])
            # Alias activity_kind -> kind for API consistency
            result["kind"] = result.pop("activity_kind", None)
            return result

    async def list_activities(
        self, focus_id: str, limit: int = 50, offset: int = 0
    ) -> list[dict[str, Any]]:
        """SELECT activity log entries for a focus, newest first."""
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT * FROM engine_activity_log
                WHERE focus_id = $1
                ORDER BY created_at DESC
                LIMIT $2 OFFSET $3
                """,
                focus_id,
                limit,
                offset,
            )
            results = []
            for row in rows:
                r = dict(row)
                if isinstance(r.get("detail"), bytes):
                    r["detail"] = json.loads(r["detail"])
                r["kind"] = r.pop("activity_kind", None)
                results.append(r)
            return results

    async def list_review_items(self, focus_id: str) -> list[dict[str, Any]]:
        """SELECT engine-created nodes not yet reviewed."""
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT * FROM kg_nodes
                WHERE focus_id = $1
                  AND provenance_type = 'engine'
                  AND (metadata->>'reviewed' IS NULL OR metadata->>'reviewed' = 'false')
                ORDER BY created_at DESC
                """,
                focus_id,
            )
            return [self._parse_row(row) for row in rows]

    async def mark_reviewed(self, node_id: str, accepted: bool) -> bool:
        """Accept or reject an engine-created node.

        - accepted=True: sets metadata.reviewed = true
        - accepted=False: deletes the node (CASCADE to edges)
        """
        async with self._pool.acquire() as conn:
            if accepted:
                result = await conn.execute(
                    """
                    UPDATE kg_nodes
                    SET metadata = metadata || '{"reviewed": true}'::jsonb,
                        updated_at = NOW()
                    WHERE id = $1
                    """,
                    node_id,
                )
                return result != "UPDATE 0"
            else:
                result = await conn.execute(
                    "DELETE FROM kg_nodes WHERE id = $1",
                    node_id,
                )
                return result != "DELETE 0"

    # ── Composite queries ──

    async def get_node_with_edges(
        self, node_id: str, focus_id: str
    ) -> dict[str, Any] | None:
        """Get a node and ALL edges where it is from_node or to_node.
        Returns {**node_fields, edges: [...]} or None."""
        node = await self.get_node(node_id, focus_id)
        if node is None:
            return None
        async with self._pool.acquire() as conn:
            rows = await conn.fetch(
                """
                SELECT * FROM kg_edges
                WHERE focus_id = $1 AND (from_node_id = $2 OR to_node_id = $2)
                ORDER BY created_at DESC
                """,
                focus_id,
                node_id,
            )
            node["edges"] = [dict(row) for row in rows]
            return node

    async def get_subgraph(
        self, focus_id: str, center_node_id: str, hops: int = 2
    ) -> dict[str, Any]:
        """Get a local subgraph: center node + N-hop neighbors.
        Returns {nodes: [...], edges: [...]}."""
        async with self._pool.acquire() as conn:
            # Use recursive CTE for N-hop traversal
            rows = await conn.fetch(
                """
                WITH RECURSIVE neighbors(node_id, depth) AS (
                    -- Base case: the center node
                    SELECT $2::text, 0
                    UNION
                    -- Recursive: traverse edges in both directions
                    SELECT
                        CASE
                            WHEN e.from_node_id = n.node_id THEN e.to_node_id
                            ELSE e.from_node_id
                        END,
                        n.depth + 1
                    FROM neighbors n
                    JOIN kg_edges e ON e.focus_id = $1
                        AND (e.from_node_id = n.node_id OR e.to_node_id = n.node_id)
                    WHERE n.depth < $3
                )
                SELECT DISTINCT node_id FROM neighbors
                """,
                focus_id,
                center_node_id,
                hops,
            )
            node_ids = [row["node_id"] for row in rows]

            if not node_ids:
                return {"nodes": [], "edges": []}

            # Fetch all nodes
            node_rows = await conn.fetch(
                """
                SELECT * FROM kg_nodes
                WHERE focus_id = $1 AND id = ANY($2)
                """,
                focus_id,
                node_ids,
            )
            nodes = [self._parse_row(row) for row in node_rows]

            # Fetch all edges between these nodes
            edge_rows = await conn.fetch(
                """
                SELECT * FROM kg_edges
                WHERE focus_id = $1
                    AND from_node_id = ANY($2)
                    AND to_node_id = ANY($2)
                """,
                focus_id,
                node_ids,
            )
            edges = [dict(row) for row in edge_rows]

            return {"nodes": nodes, "edges": edges}
