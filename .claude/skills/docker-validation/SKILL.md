---
name: docker-validation
description: Validates Docker Compose configuration syntax. Use when modifying docker-compose.yml or adding services.
---

# Docker / Compose Validation

```bash
docker compose config --quiet 2>&1   # Must pass — valid compose syntax
```

## Rules

- Do NOT modify `docker-compose.yml` unless the spec explicitly requires it
- New services must have health checks
- Environment variables should reference `.env` not hardcoded values
- Exposed ports must not conflict with existing services
