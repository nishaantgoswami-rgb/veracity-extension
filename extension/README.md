# Veracity Browser Extension

News credibility checker - know the truth before you share.

## Development Setup

```bash
# Install dependencies (optional, for watch mode)
npm install

# Build extension
npm run build

# Watch for changes (rebuilds automatically)
npm run dev

# Package for Chrome Web Store
npm run package
```

## Testing in Chrome

1. Build the extension: `npm run build`
2. Open Chrome and go to `chrome://extensions/`
3. Enable "Developer mode" (toggle in top right)
4. Click "Load unpacked"
5. Select the `extension/dist` folder
6. Navigate to a supported news site (e.g., ndtv.com, thehindu.com)
7. You should see a floating badge on article pages

## Supported Sites

- NDTV (ndtv.com)
- The Hindu (thehindu.com)
- Indian Express (indianexpress.com)
- Republic World (republicworld.com)
- Zee News (zeenews.india.com)
- Times Now (timesnownews.com)
- The Wire (thewire.in)
- Scroll.in (scroll.in)
- Newslaundry (newslaundry.com)
- OpIndia (opindia.com)
- Swarajya (swarajyamag.com)
- Hindustan Times (hindustantimes.com)
- Times of India (timesofindia.indiatimes.com)
- Firstpost (firstpost.com)
- News18 (news18.com)
- The Print (theprint.in)
- The Quint (thequint.com)
- Deccan Herald (deccanherald.com)
- Livemint (livemint.com)
- Moneycontrol (moneycontrol.com)

## Project Structure

```
extension/
├── manifest.json          # Chrome extension manifest (v3)
├── src/
│   ├── content/           # Content scripts (injected into pages)
│   │   ├── content.js     # Article detection & badge
│   │   └── content.css    # Badge styling
│   ├── popup/             # Extension popup
│   │   ├── index.html
│   │   ├── popup.css
│   │   └── popup.js
│   └── background/        # Service worker
│       └── background.js
├── public/
│   └── icons/             # Extension icons
├── scripts/
│   ├── build.js           # Build script
│   └── generate-icons.js  # Icon generator
└── dist/                  # Built extension (load this in Chrome)
```

## Current Status

**Phase 1A: Basic Badge** (in progress)
- [x] Extension structure
- [x] Content script with article detection
- [x] Floating badge UI
- [x] Mock credibility scores
- [ ] Real API integration

## Mock Mode

Currently running in mock mode - scores are generated based on hostname reputation. To enable real API:

1. Deploy the Veracity API
2. Update `CONFIG.API_URL` in `src/content/content.js`
3. Set `CONFIG.MOCK_MODE = false`
