### Docker / Compose Validation

```bash
docker compose config --quiet    # Must pass — valid compose syntax
```

Rules:
- Do NOT modify `docker-compose.yml` unless the spec explicitly requires it
- New services must have health checks
- Environment variables should reference `.env` not hardcoded values
- Exposed ports must not conflict with existing services
