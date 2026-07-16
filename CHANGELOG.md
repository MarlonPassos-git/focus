# Changelog

All notable changes to Focus are documented in this file.

## Unreleased

### Added

- Manage named blocking profiles, weekly schedules, and manual timed sessions.
- Provide a Ratatui interface for profile, domain, and schedule management.
- Reconcile scheduled blocking every minute through generated systemd units.
- Synchronize active domains to a configurable Chromium managed
  `URLBlocklist` policy.
- Apply Chromium blocking during scheduled syncs and manual profile sessions.
- Clear Chromium blocking together with the managed hosts block during reset.
- Load existing configurations without requiring the new
  `chromium_policy_path` setting.

### Changed

- Preserve user-owned hosts entries by replacing only Focus's marked block.
- Normalize URL input into validated, unique domain names before blocking.
