# Changelog

All notable changes to Focus are documented in this file.

## Unreleased

### Added

- Manage named blocking profiles, weekly schedules, and manual timed sessions.
- Provide a Ratatui interface for profile, domain, and schedule management.
- Reconcile scheduled blocking every minute through generated systemd units.
- Provide a Manifest V3 companion extension with a local custom block page.
- Synchronize active domains, profiles, and release times through Chromium
  managed extension storage.
- Redirect blocked top-level navigations with dynamic DNR rules.
- Apply Chromium redirect state during scheduled syncs and manual sessions.
- Clear Chromium redirect state together with the managed hosts block.
- Load existing configurations without requiring the new
  `chromium_policy_path` setting.
- Temporarily allow multiple scheduled Domains through the interactive
  `focus break` command.
- Reconcile active Breaks across hosts and Chromium policy with precise
  systemd expiry and periodic recovery.
- Report active Break expirations in the configured timezone.
- Offer a `chromium` Cargo feature with managed policy, embedded localhost
  block page, and a rootless systemd service.

### Changed

- Organize primary TUI and secondary Chrome extension as monorepo packages.
- Replace native `URLBlocklist` enforcement with extension-managed redirects,
  while retaining `/etc/hosts` as fallback enforcement.
- Preserve user-owned hosts entries by replacing only Focus's marked block.
- Normalize URL input into validated, unique domain names before blocking.
- Keep the selected TUI item visible while navigating long lists.
- Move the custom block page from the extension package into the feature-gated
  Rust binary so keyboard extensions can operate on a normal localhost page.
