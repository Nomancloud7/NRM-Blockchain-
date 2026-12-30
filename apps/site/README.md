# NRM project website

The homepage is a dependency-free static site in `index.html`, `styles.css`, and `script.js`. It uses system fallbacks and an optional Google Fonts import; the page remains usable if the font host is unavailable.

## Preview locally

From the repository root, run:

```sh
python3 -m http.server 8000
```

Open `http://localhost:8000/apps/site/`. No build step, package installation, deployment, or live blockchain connection is needed.

All network details on the site are conceptual. NRM has no live network or issued token.
