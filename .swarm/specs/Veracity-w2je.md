# Add search provider env vars to docker-compose and .env.example

## Bead: Veracity-w2je

## Description

Update deployment config with new search provider environment variables.

Variables to add:
- VERACITY_SEARCH_PROVIDERS=serper,brave,searxng (provider priority order)
- SERPER_API_KEY= (required if serper in providers list)
- BRAVE_SEARCH_API_KEY= (required if brave in providers list)
- VERACITY_SEARCH_CACHE_TTL_SECONDS=300

Update:
1. .env.example — add all vars with comments explaining each
2. docker-compose.yml — pass vars to investigation-engine service
3. scripts/swarm/ configs — add vars to engine config templates

**Files:** .env.example, docker-compose.yml, scripts/swarm/*.conf.sh

## Reference

See existing search tool at engine/src/orchestrator/tools/search_web.py for the current implementation.
See engine/src/orchestrator/inquiry.py and engine/src/orchestrator/research.py for call sites.
