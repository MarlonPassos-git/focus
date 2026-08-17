# focus-chrome-extension

Optional Focus companion package. Manifest V3 extension converts managed
`blockedReasons` into top-level navigation redirects to the loopback page
served by the Rust binary's `chromium` feature.

## Install unpacked

1. Run `pnpm install` and `pnpm build` in this directory.
2. Build and install `focus-tui` with `--features chromium`.
3. Configure `chromium_policy_path` for the browser in use.
4. Open `chrome://extensions` and enable **Developer mode**.
5. Select **Load unpacked** and choose `dist`.
6. Run `sudo focus sync`.
7. Reload `chrome://policy` once during first setup.

Stable extension ID: `bakopikenojlbifnfhhobibnhgjfplme`.

## Runtime

- `background.js` reads `chrome.storage.managed`.
- Dynamic DNR rules match main-frame requests for active domains.
- Redirect target is the managed `blockedPageUrl` loopback origin.
- Domain, profiles, and release time travel as encoded query metadata.
- Policy changes replace rules atomically without browser restart.

The extension does not package HTML, CSS, or page JavaScript. This keeps its
release independent while letting ordinary content-script extensions operate
on the resulting `http://127.0.0.1:…` page.

## Development

WXT owns development, production build, and zip packaging:

```bash
pnpm dev
pnpm build
pnpm test
pnpm zip
```

Production output is written directly to `dist`. The test command rebuilds it
and validates the generated manifest, background worker, safe localhost
redirects, absence of block-page assets, and stable extension ID.
