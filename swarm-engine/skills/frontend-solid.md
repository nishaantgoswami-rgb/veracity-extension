### Frontend Validation (SolidJS + TypeScript)

Run these commands in order. If any FAIL, stop and report the failure.

```bash
cd frontend && npx tsc --noEmit   # Must pass — no type errors
```

Rules:
- SolidJS reactive patterns: use `createSignal`, `createEffect`, `createMemo` correctly
- No React patterns (`useState`, `useEffect`) — this is SolidJS
- API response types must match backend struct definitions
- Error states handled in UI (loading, error, empty)
- Tailwind CSS for styling — no inline style objects
