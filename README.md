# Focus

Focus is a Linux website blocker organized as a small monorepo. Scheduling,
system enforcement, browser redirects, and the blocked-page experience stay in
separate packages with one shared purpose.

## Packages

| Package | Role | Status |
| --- | --- | --- |
| [`focus-tui`](packages/focus-tui) | Profiles, schedules, CLI/TUI, `/etc/hosts`, Chromium policy, and systemd timer | Primary |
| [`focus-chrome-extension`](packages/focus-chrome-extension) | Local Manifest V3 redirect and custom blocked page | Optional companion |

The primary package always blocks through `/etc/hosts`. The extension upgrades
the browser experience from a network error to a fast local page that explains
which site and profile are active and when access returns.

```text
focus sync
  ├─ writes active domains to /etc/hosts
  └─ writes blockedReasons to Chromium managed storage
       └─ extension creates DNR redirects
            └─ chrome-extension://…/blocked.html
```

No blocked-page font, image, script, or stylesheet is fetched from the network.

## Build and install

Build the primary package from repository root:

```bash
cargo build --workspace --release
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
```

Chromium users can keep the default:

```toml
chromium_policy_path = "/etc/chromium/policies/managed/focus.json"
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
managed policy written by the primary package. Later schedule changes are
picked up automatically by `chrome.storage.onChanged`.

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

## Project lineage

Focus began from [ChetanXpro/focus](https://github.com/ChetanXpro/focus). This
fork is maintained by
[MarlonPassos-git](https://github.com/MarlonPassos-git) as an independent
continuation.
