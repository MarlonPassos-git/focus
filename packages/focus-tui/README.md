# Focus

Focus is a Linux website blocker with profiles, weekly schedules, a Ratatui TUI,
Chromium managed policies, and systemd timer integration.

## Acknowledgements and Project Lineage

Focus began from [ChetanXpro/focus](https://github.com/ChetanXpro/focus). Thank
you to ChetanXpro and the original contributors for creating the project and
providing the foundation for this work.

This fork is maintained by
[MarlonPassos-git](https://github.com/MarlonPassos-git) as an independent
continuation. It keeps the original idea alive while evolving the application
with scheduled profiles, a terminal interface, safer hosts-file management,
systemd automation, and Chromium policy integration.

It keeps system and browser blocking synchronized. The hosts backend edits only
a managed block inside the hosts file:

```text
# BEGIN FOCUS MANAGED BLOCK
0.0.0.0 youtube.com
::1 youtube.com
# END FOCUS MANAGED BLOCK
```

Everything outside that block is preserved.

The Chromium backend owns one JSON file containing the same active domains:

```json
{
  "URLBlocklist": [
    "reddit.com",
    "youtube.com"
  ]
}
```

## Features

- Profiles such as `work`, `study`, or `deep-work`
- Domains per profile
- Weekly schedules per profile
- Timezone-aware schedule checks, defaulting to `America/Sao_Paulo`
- Idempotent `focus sync` across hosts and Chromium `URLBlocklist`
- Ratatui TUI for profile/domain/schedule management
- `systemd` timer units for automatic reconciliation
- Manual session mode compatible with the old `focus --time 1h --task work`

## Build

```bash
cargo build --release
```

Install the binary somewhere in `PATH`:

```bash
sudo install -Dm755 target/release/focus /usr/local/bin/focus
```

## Quick Start

Create the system config:

```bash
sudo focus init
```

Open the TUI:

```bash
sudo focus tui
```

Install automatic sync:

```bash
sudo focus systemd install
```

The timer runs `focus sync` every minute. The app decides whether anything
should be blocked from the profile schedules in `/etc/focus/config.toml`.

## Config

Default path:

```text
/etc/focus/config.toml
```

Example:

```toml
timezone = "America/Sao_Paulo"
hosts_path = "/etc/hosts"
chromium_policy_path = "/etc/chromium/policies/managed/focus.json"

[profiles.work]
enabled = true
description = "Workday focus block"
domains = [
    "youtube.com",
    "reddit.com",
    "x.com",
    "instagram.com",
]

[[profiles.work.schedules]]
days = ["Mon", "Tue", "Wed", "Thu", "Fri"]
start = "09:00"
end = "12:00"

[[profiles.work.schedules]]
days = ["Mon", "Tue", "Wed", "Thu", "Fri"]
start = "13:00"
end = "18:00"
```

`chromium_policy_path` is configurable for distribution-specific locations.
Google Chrome installations commonly use
`/etc/opt/chrome/policies/managed/focus.json` instead. Existing Focus configs
without this setting use the Chromium default automatically.

## Chromium Policy

Every `focus sync`, manual session, and reset writes the active domain set to
both `/etc/hosts` and the configured Chromium policy. Domains added to an active
profile appear in both targets on the next sync.

Chromium supports dynamic `URLBlocklist` policy refresh, so new navigations are
blocked without depending on a fresh DNS connection. Open `chrome://policy` and
reload policies to inspect the effective list immediately.

The Focus-owned JSON must be the only managed file that defines
`URLBlocklist`; defining the same policy in multiple files has undefined
precedence.

Day ranges are accepted by CLI/TUI input:

```text
Mon..Fri 09:00 12:00
Mon..Fri 13:00 18:00
```

## CLI

```bash
focus status
sudo focus sync
sudo focus reset
sudo focus session --profile work --time 45m
```

Profiles:

```bash
focus profile list
sudo focus profile add study
sudo focus profile enable work
sudo focus profile disable work
sudo focus profile remove study
```

Domains:

```bash
focus domain list work
sudo focus domain add work youtube.com
sudo focus domain add work https://reddit.com/r/rust
sudo focus domain remove work youtube.com
```

Schedules:

```bash
focus schedule list work
sudo focus schedule add work --days Mon..Fri --start 09:00 --end 12:00
sudo focus schedule remove work 0
```

Systemd:

```bash
focus systemd print
sudo focus systemd install
sudo focus systemd uninstall
```

Use `--config` to test without touching the real system:

```bash
focus --config /tmp/focus/config.toml status
```

## TUI

```bash
sudo focus tui
```

Keys:

```text
1/2/3/4  switch views
tab      next view
j/k      move selection
a        add item
d        delete item
space    toggle selected profile
s        sync now
r        reload config
q        quit
```

Schedule input in the TUI uses:

```text
<days> <start> <end>
```

Example:

```text
Mon..Fri 09:00 12:00
```

## Development

Run all checks:

```bash
cargo fmt
cargo clippy -- -D warnings
cargo test
```

Tests live under `src/__tests__/*.{unit,integration}.spec.rs` and use temporary
files for hosts and Chromium policy sync coverage.
