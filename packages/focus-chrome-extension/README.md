# focus-chrome-extension

Optional Focus companion package. Manifest V3 extension converts managed
`blockedReasons` into top-level navigation redirects and serves a bundled block
page without network dependencies.

## Install unpacked

1. Run `pnpm install` and `pnpm build` in this directory.
2. Build and install `focus-tui` from repository root.
3. Configure `chromium_policy_path` for the browser in use.
4. Open `chrome://extensions` and enable **Developer mode**.
5. Select **Load unpacked** and choose `dist`.
6. Run `sudo focus sync`.
7. Reload `chrome://policy` once during first setup.

Stable extension ID: `bakopikenojlbifnfhhobibnhgjfplme`.

## Runtime

- `background.js` reads `chrome.storage.managed`.
- Dynamic DNR rules match main-frame requests for active domains.
- Redirect target is the bundled `blocked.html?domain=…` page.
- Block page selects matching profile and release time from managed state.
- Policy changes replace rules atomically without browser restart.

`blocked.html` reserves all content tracks before managed state resolves. It
uses system fonts, fixed SVG dimensions, local CSS/JS, and transform/opacity-only
motion to avoid layout shifts.

## Development

WXT owns development, production build, and zip packaging:

```bash
pnpm dev
pnpm build
pnpm test
pnpm zip
```

Production output is written directly to `dist`. The test command rebuilds it
and validates the generated manifest, background worker, blocked page assets,
and stable extension ID.
