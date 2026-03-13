## Review: Investigation Engine Docker Compose
### Status: NEEDS_CHANGES

### Issue 1 (highest priority)
File: docker-compose.yml:151-152
Problem: The spec explicitly states NOT to use `condition: service_healthy` for investigation-engine in the api service's depends_on to avoid circular waits. The implementation has `condition: service_healthy` which contradicts the spec.
Fix: Remove `condition: service_healthy` from the investigation-engine dependency in the api service. Change from:
```yaml
      investigation-engine:
        condition: service_healthy
```
to:
```yaml
      investigation-engine:
```

### Summary

The implementation otherwise matches the spec:
- ✅ Neo4j service added with correct configuration (image, ports, environment, volumes, healthcheck, networks)
- ✅ Investigation engine service added with correct configuration (build context, environment variables, volumes, healthcheck, networks)
- ✅ Volumes (neo4j_data, engine_data) added
- ✅ API service has INVESTIGATION_ENGINE_URL environment variable
- ✅ docker-compose config validates without errors
- ❌ API service depends_on investigation-engine incorrectly uses `condition: service_healthy` per the issue above
