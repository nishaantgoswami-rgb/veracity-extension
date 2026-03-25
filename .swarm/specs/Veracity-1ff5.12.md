# Fix login modal false promises

## Target File

`crates/desktop/ui/src/lib/components/LoginModal.svelte`

## What To Do

1. Find the subtitle/pitch copy at line 121:
```
"Sync your settings across devices and unlock premium features"
```

2. Replace with honest copy that matches current beta reality:
```
"Sign in to save your research history and get the most out of Veracity."
```

3. Check for any other references to "premium features", "cloud sync", or "unlock" in the component. Remove or update each one.

4. If there are disabled/greyed-out premium feature indicators anywhere in the modal, either remove them or add a "Coming in a future release" note.

5. Verify the signup form works end-to-end: email field, password field (min 8 chars), and Google OAuth button. If GitHub OAuth is configured in the codebase but not shown, that's fine — only show what's configured.

## What NOT To Do

- Do NOT change the auth logic (GoTrue client, token handling)
- Do NOT remove the OAuth buttons
- Do NOT change the form validation
- Do NOT modify the Terms/Privacy links
- Do NOT add password reset — that's a separate task

## Verification

```bash
cd crates/desktop/ui
npm run check 2>&1 | tail -20
```
