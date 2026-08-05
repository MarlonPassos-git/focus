# focus-tui

Primary Focus package. Rust binary owns profiles, schedules, terminal UI,
`/etc/hosts` enforcement, Chromium managed state, and systemd synchronization.

## Features

- Profiles such as `work`, `study`, or `deep-work`
- Domains and weekly schedules per profile
- Timezone-aware checks, defaulting to `America/Sao_Paulo`
- Ratatui management interface
- Idempotent hosts and Chromium policy writes
- One-minute systemd reconciliation
- Manual timed sessions
- Interactive multi-domain Breaks for scheduled blocking
- Release-time metadata for the companion Chrome extension

## Config

Default path: `/etc/focus/config.toml`.

```toml
timezone = "America/Sao_Paulo"
hosts_path = "/etc/hosts"
chromium_policy_path = "/etc/chromium/policies/managed/focus.json"
break_duration_ms = 300000

[profiles.work]
enabled = true
description = "Workday focus block"
domains = ["youtube.com", "reddit.com", "x.com", "instagram.com"]

[[profiles.work.schedules]]
days = ["Mon", "Tue", "Wed", "Thu", "Fri"]
start = "09:00"
end = "12:00"

[[profiles.work.schedules]]
days = ["Mon", "Tue", "Wed", "Thu", "Fri"]
start = "13:00"
end = "18:00"
```

Google Chrome commonly reads managed policy from
`/etc/opt/chrome/policies/managed/focus.json`. Chromium commonly reads
`/etc/chromium/policies/managed/focus.json`.

## Blocking backends

Focus preserves every user-owned hosts entry and replaces only its marked
block:

```text
# BEGIN FOCUS MANAGED BLOCK
0.0.0.0 youtube.com
::1 youtube.com
# END FOCUS MANAGED BLOCK
```

Managed browser policy contains extension state instead of a native URL
blocklist:

```json
{
  "URLBlocklist": [],
  "3rdparty": {
    "extensions": {
      "bakopikenojlbifnfhhobibnhgjfplme": {
        "blockedReasons": [
          {
            "domain": "youtube.com",
            "profileNames": ["work"],
            "blockedUntil": "2026-07-17T21:00:00Z"
          }
        ]
      }
    }
  }
}
```

`/etc/hosts` remains the enforcement fallback. The companion extension reads
managed state and redirects top-level navigation before network resolution.

## CLI

```bash
focus status
sudo focus sync
sudo focus reset
sudo focus break
sudo focus session --profile work --time 45m
```

`focus break` requires root and an active `focus-sync.timer`. It lists Domains
targeted by active Schedules, including Domains already in a Break. Use arrows
or `j/k` to move, `space` to select multiple Domains, `enter` to start, and
`esc` to cancel. A repeated selection restarts that Domain's configured Break
duration. Breaks do not affect manual `focus session` blocks.

Valid `break_duration_ms` values range from `1` through `3600000`. Existing
configs without the setting keep the five-minute default.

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

## TUI

```bash
sudo focus tui
```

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

Schedule input shape: `<days> <start> <end>`, for example
`Mon..Fri 09:00 12:00`.

## Development

From repository root:

```bash
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Rust tests live under `src/__tests__/*.{unit,integration}.spec.rs`.
