## Review: Investigation Engine Proxy (Veracity-dpi)
### Status: NEEDS_CHANGES

### Issue 1 (highest priority - BLOCKING BUILD)
File: crates/api/src/routes/api/investigate.rs:73-74
Problem: Invalid Rust syntax in function signature - has a type without a parameter name: `axum::extract::Request mut req,`. This causes a compilation error with "unclosed delimiter" because the parser gets confused.
Fix: Remove the invalid second parameter. Use `AuthUser` extractor (from auth.rs) to get the user ID instead of trying to extract from the raw request.

### Issue 2 (critical - wrong type)
File: crates/api/src/routes/api/investigate.rs:62,132
Problem: Code references `crate::auth::UserId` which does not exist in the auth module. The correct type is `AuthUser` with an `id: Uuid` field.
Fix: Change the code to use `AuthUser` as an extractor in the handler function signature, or access it via request extensions using the correct type name.

### Issue 3 (SSE parsing broken)
File: crates/api/src/routes/api/investigate.rs:145-173
Problem: The SSE parsing treats each line independently, but SSE events are multi-line (event name on one line, data on the next). The current implementation will lose event names since it only returns after processing one line.
Fix: Buffer lines until encountering a blank line (end of event), then construct the complete Event with both event name and data.

### Issue 4 (missing SSE headers)
File: crates/api/src/routes/api/investigate.rs:135
Problem: The SSE response doesn't set Cache-Control: no-cache and Connection: keep-alive headers as required by the spec.
Fix: Add `.header("Cache-Control", "no-cache").header("Connection", "keep-alive")` to the Sse response.

### Issue 5 (incomplete implementation)
File: crates/api/src/routes/api/investigate.rs (entire file)
Problem: The spec requires updating docker-compose.yml to add INVESTIGATION_ENGINE_URL to the API service, but this was not done.
Fix: Add the investigation_engine_url environment variable to docker-compose.yml api service.

### Issue 6 (get_user_id function broken)
File: crates/api/src/routes/api/investigate.rs:61-67
Problem: The get_user_id function signature is invalid - it takes State as a parameter but never uses it, and the type annotation is malformed.
Fix: Remove this helper function and use `AuthUser` extractor directly in handlers.
