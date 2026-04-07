# Review: Veracity-kz7g.2.1 — Persist canonical workspace contract fields

### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: `crates/service/src/workspace.rs:13-26`
Problem: The `to_dto` function does not map the three new fields (`workspace_type`, `engine_status`, `last_reviewed_at`) from `CoreWorkspace` to the service `Workspace` DTO. This causes data loss—the frontend will always receive empty/null values for these fields even though they are stored correctly.
Fix: Add the missing field mappings in `to_dto`:
```rust
fn to_dto(ws: CoreWorkspace) -> Workspace {
    Workspace {
        id: ws.id.to_string(),
        name: ws.name,
        description: ws.description,
        topics: ws.topics,
        session_count: ws.session_count,
        template: ws.template,
        workspace_type: ws.workspace_type,      // ADD THIS
        status: ws.status,
        monitoring_enabled: ws.monitoring_enabled,
        engine_status: ws.engine_status,        // ADD THIS
        last_reviewed_at: ws.last_reviewed_at.map(|dt| dt.to_rfc3339()), // ADD THIS
        created_at: ws.created_at.to_rfc3339(),
        updated_at: ws.updated_at.to_rfc3339(),
    }
}
```

### Issue 2
File: `crates/core/src/storage/sqlite/connection.rs:84-105`
Problem: The SQLite migration list ends at version 4. The new columns (`workspace_type`, `engine_status`, `last_reviewed_at`) are not being added via migration. Existing SQLite databases will work due to backward-compatible `try_get` fallbacks in `row_to_workspace`, but new installations will be missing these columns.
Fix: Add migration entries after version 4:
```rust
let migrations = vec![
    // ... existing migrations 1-4 ...
    (
        5,
        "add_workspace_type",
        "ALTER TABLE workspaces ADD COLUMN workspace_type TEXT NOT NULL DEFAULT 'research'",
    ),
    (
        6,
        "add_workspace_engine_status",
        "ALTER TABLE workspaces ADD COLUMN engine_status TEXT",
    ),
    (
        7,
        "add_workspace_last_reviewed_at",
        "ALTER TABLE workspaces ADD COLUMN last_reviewed_at TEXT",
    ),
];
```

### Summary
The core `Workspace` struct, both repository implementations (SQLite and Postgres), the service DTO types, and the TypeScript types are all correctly updated. The Postgres migration file exists and is properly structured. However, the service layer's `to_dto` conversion is missing the new field mappings, and SQLite lacks the corresponding migration entries. Once these two issues are addressed, the implementation will be complete.
