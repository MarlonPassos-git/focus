# Project Instructions

## Local release installation

- This workstation always uses the complete Chromium variant. Every local
  release build or installation MUST include `--features chromium`. Never
  install an unfeatured/minimal binary here.
- Minimal builds are only for CI/distribution validation. They must not replace
  `target/release/focus` immediately before a local installation.
- After any user-facing app change or version update, build the release and
  update the executable returned by `command -v focus` before considering the
  work complete.
- For the locally used complete variant, run
  `cargo build --workspace --release --features chromium`, install
  `target/release/focus` at `/usr/local/bin/focus`, then verify the installed
  executable.
- Never claim the installed app was updated when `sudo` or another permission
  requirement blocked installation. Leave the exact install command ready for
  the user and verify it after they run it.
