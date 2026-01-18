# Veracity Browser Extension

**AI-powered news credibility checker for Indian news websites.**

Know the truth before you share. Get instant credibility scores on news articles.

## How It Works

1. Visit any supported Indian news website
2. A floating badge appears on article pages showing a credibility score
3. Click to expand and see detailed analysis (claims, sources, emotional language)
4. Analysis is powered by the Veracity API using LLMs

## Privacy & Security

**We take your privacy seriously.** This extension:

- **Only runs on whitelisted news domains** (see Supported Sites below)
- **Does NOT read:** passwords, forms, cookies, localStorage, personal data
- **Does NOT run on:** login pages, account pages, payment pages, profile pages
- **Only sends to API:** article URL, headline, and public article text
- **Sanitizes data:** strips any accidental PII (emails, phones) before sending
- **Open source:** audit the code yourself

See `src/content/content.js` for the full security implementation.

## Supported Sites

| Site | Domain |
|------|--------|
| The Hindu | thehindu.com |
| Indian Express | indianexpress.com |
| NDTV | ndtv.com |
| Hindustan Times | hindustantimes.com |
| Times of India | timesofindia.indiatimes.com |
| Scroll.in | scroll.in |
| The Wire | thewire.in |
| Newslaundry | newslaundry.com |
| The Print | theprint.in |
| The Quint | thequint.com |
| Firstpost | firstpost.com |
| News18 | news18.com |
| Zee News | zeenews.india.com |
| Times Now | timesnownews.com |
| Republic World | republicworld.com |
| OpIndia | opindia.com |
| Swarajya | swarajyamag.com |
| Deccan Herald | deccanherald.com |
| Livemint | livemint.com |
| Moneycontrol | moneycontrol.com |

## Installation

### From Chrome Web Store (Coming Soon)

The extension will be available on the Chrome Web Store.

### Manual Installation (Developer Mode)

1. Clone this repository
2. Build the extension:
   ```bash
   cd extension
   npm install  # or: bun install
   npm run build
   ```
3. Open Chrome → `chrome://extensions/`
4. Enable "Developer mode" (top right toggle)
5. Click "Load unpacked"
6. Select the `extension/dist` folder

## Development

```bash
# Install dependencies
bun install

# Build extension
bun run build

# The built extension is in dist/
# Load dist/ folder in Chrome as unpacked extension
```

## Project Structure

```
extension/
├── manifest.json          # Chrome Manifest V3
├── src/
│   ├── content/
│   │   ├── content.js     # Article detection, security checks, badge UI
│   │   └── content.css    # Badge styling
│   ├── popup/
│   │   ├── index.html     # Popup UI
│   │   ├── popup.css
│   │   └── popup.js
│   └── background/
│       └── background.js  # Service worker, caching
├── public/icons/          # Extension icons
├── scripts/build.js       # Build script
└── dist/                  # Built extension (load this in Chrome)
```

## API Dependency

This extension requires the Veracity API service to function. The extension sends article content to `https://veracity-api.mahakalp.workers.dev` for analysis.

**Without the API, the extension cannot analyze articles.**

If you want to run your own instance:
1. Deploy your own analysis API
2. Update `CONFIG.API_URL` in `src/content/content.js`

## Contributing

We welcome security reports and suggestions:

1. **Security Issues**: Email security@veracity.life (do not open public issues)
2. **Bug Reports**: Open a GitHub issue with steps to reproduce
3. **Suggestions**: Open a GitHub issue describing the improvement

## License

**Source-Available** - see [LICENSE](LICENSE) file.

This code is published for transparency and security auditing. You may view and inspect the code, but modification and redistribution require written permission.

## Links

- Website: [veracity.life](https://veracity.life)
- API Documentation: Coming soon
- Report Issues: [GitHub Issues](https://github.com/veracity-news/extension/issues)
