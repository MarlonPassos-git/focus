# Chromium feature

Cargo feature `chromium` is the boundary between core Focus and browser
integration.

| Capability | Default binary | `--features chromium` |
| --- | --- | --- |
| CLI, TUI, profiles, schedules, Breaks | Yes | Yes |
| `/etc/hosts` enforcement | Yes | Yes |
| Chromium managed policy | No | Yes |
| Embedded localhost block page | No | Yes |
| `focus serve` and `focus-page.service` | No | Yes |

## Runtime flow

```text
focus sync
  ├─ updates the managed /etc/hosts block
  └─ writes Chromium managed storage
       ├─ blockedPageUrl = http://127.0.0.1:47891
       └─ blockedReasons = domain/profile/release metadata

extension background worker
  └─ creates main-frame DNR redirects
       └─ /blocked?domain=…&profile=…&until=…

focus-page.service
  └─ focus serve embeds and serves HTML, CSS, and JavaScript
```

The extension never reads Focus config files and never owns the page assets.
It accepts only an HTTP loopback URL from managed storage. The server binds
only to a loopback IP and serves fixed embedded routes with a restrictive CSP.

Query parameters are display metadata, not authorization or enforcement.
Blocking remains enforced by `/etc/hosts`; the extension intercepts top-level
navigation early enough to show the local page before DNS resolution.

## Ownership

- `packages/focus-tui/src/chromium.rs`: managed policy contract.
- `packages/focus-tui/src/chromium_server.rs`: loopback HTTP server.
- `packages/focus-tui/assets/chromium/blocked-page`: embedded page source.
- `packages/focus-tui/src/systemd.rs`: synchronization and page services.
- `packages/focus-chrome-extension`: policy-to-DNR adapter only.

The application release process can publish the extension independently. Cargo
only decides whether a Focus binary includes the Chromium-side integration.
