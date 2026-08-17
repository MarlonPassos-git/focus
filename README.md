# Focus

Focus is a Linux website blocker organized as a small monorepo. Scheduling,
system enforcement, browser redirects, and the blocked-page experience stay in
separate packages with one shared purpose.

## Packages

| Package | Role | Status |
| --- | --- | --- |
| [`focus-tui`](packages/focus-tui) | Profiles, schedules, CLI/TUI, `/etc/hosts`, and systemd synchronization | Primary |
| [`focus-chrome-extension`](packages/focus-chrome-extension) | Manifest V3 integration with the optional local block page | Optional companion |

The default Rust binary blocks only through `/etc/hosts`. Cargo feature
`chromium` adds managed Chromium policy, the embedded localhost page server,
and its systemd service. The extension redirects before DNS resolution, so the
page remains reachable and regular keyboard extensions can run on its `http`
URL.

```text
focus sync
  ├─ writes active domains to /etc/hosts
  └─ [chromium] writes blockedReasons + blockedPageUrl to managed storage
       └─ extension creates DNR redirects
            └─ http://127.0.0.1:47891/blocked?domain=…
```

No blocked-page font, image, script, or stylesheet is fetched from the network.

## Build and install

Build the minimal TUI/hosts variant from repository root:

```bash
cargo build --workspace --release
```

Build the complete local variant with Chromium integration:

```bash
cargo build --workspace --release --features chromium
sudo install -Dm755 target/release/focus /usr/local/bin/focus
```

Create config and automatic synchronization:

```bash
sudo focus init
sudo focus systemd install
sudo focus sync
```

Temporarily open one or more domains blocked by active schedules:

```bash
sudo focus break
```

Break selection is interactive and uses the global `break_duration_ms` value
from `/etc/focus/config.toml`. The default is `300000` milliseconds (five
minutes). `focus-sync.timer` must be installed and active so scheduled blocking
can recover after a reboot or transient expiry failure.

Google Chrome users should set this config path in `/etc/focus/config.toml`:

```toml
chromium_policy_path = "/etc/opt/chrome/policies/managed/focus.json"
chromium_blocked_page_bind = "127.0.0.1:47891"
```

Chromium users can keep the default:

```toml
chromium_policy_path = "/etc/chromium/policies/managed/focus.json"
chromium_blocked_page_bind = "127.0.0.1:47891"
```

## Install the Chrome extension

Build the extension with the same WXT toolchain used by the other browser
extension projects:

```bash
cd packages/focus-chrome-extension
pnpm install
pnpm build
```

Then:

1. Open `chrome://extensions`.
2. Enable **Developer mode**.
3. Select **Load unpacked**.
4. Choose `packages/focus-chrome-extension/dist`.
5. Run `sudo focus sync`.
6. Open `chrome://policy` and select **Reload policies** for the first setup.

Extension ID is fixed as `bakopikenojlbifnfhhobibnhgjfplme`, matching the
managed policy written by the `chromium` variant. Later schedule changes are
picked up automatically by `chrome.storage.onChanged`. The block page itself
belongs to the Rust binary; the extension package contains only integration
logic.

The Focus policy intentionally leaves `URLBlocklist` empty. Native
`URLBlocklist` entries take precedence and show Chrome's non-customizable
“organization” page instead of the extension page.

## Development

Run repository checks with one command:

```bash
make check
```

Package the extension with WXT. Artifact is written inside
`packages/focus-chrome-extension/dist`:

```bash
make package-extension
```

Visual reference for the blocked page:
[`docs/design/focus-blocked-page-concept.png`](docs/design/focus-blocked-page-concept.png).
Feature boundary and runtime ownership:
[`docs/architecture/chromium-feature.md`](docs/architecture/chromium-feature.md).

## Project lineage

Focus began from [ChetanXpro/focus](https://github.com/ChetanXpro/focus). This
fork is maintained by
[MarlonPassos-git](https://github.com/MarlonPassos-git) as an independent
continuation.
