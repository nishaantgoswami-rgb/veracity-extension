# Frontend API client for inquiries

## Bead: Veracity-tmgh.9

## Description

Create crates/desktop/ui/src/lib/api/inquiry.ts with functions: fetchInquiryHistory(limit, offset), fetchInquiry(id), deleteInquiryRemote(id). Use existing auth token pattern from the codebase.

## Files

- `crates/desktop/ui/src/lib/api/inquiry.ts` — NEW: API client functions

## Details

### API functions

```typescript
import type { Inquiry } from '../types/inquiry';

const API_BASE = '/api/v1';

export async function fetchInquiryHistory(limit = 30, offset = 0): Promise<Inquiry[]> {
  const res = await fetch(`${API_BASE}/inquiries?limit=${limit}&offset=${offset}`);
  if (!res.ok) return [];
  return res.json();
}

export async function fetchInquiry(id: string): Promise<Inquiry | null> {
  const res = await fetch(`${API_BASE}/inquiries/${encodeURIComponent(id)}`);
  if (!res.ok) return null;
  return res.json();
}

export async function deleteInquiryRemote(id: string): Promise<boolean> {
  const res = await fetch(`${API_BASE}/inquiries/${encodeURIComponent(id)}`, {
    method: 'DELETE',
  });
  return res.ok;
}
```

**Check the existing codebase** for how API calls are made (auth headers, base URL, error handling). Look at:
- `crates/desktop/ui/src/lib/` for existing fetch patterns
- Any existing API client modules

If there's an auth token pattern (e.g., adding Authorization header), replicate it. If there's a shared fetch wrapper, use it.

**URL encoding**: Always use `encodeURIComponent(id)` for path parameters.

## Reference

See existing API call patterns in the frontend codebase.
See `crates/desktop/ui/src/lib/types/inquiry.ts` for type definitions.
