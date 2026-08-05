# Project Instructions

## Local release installation

- After any user-facing app change or version update, build the release and
  update the executable returned by `command -v focus` before considering the
  work complete.
- For this project, run `cargo build --workspace --release`, install
  `target/release/focus` at `/usr/local/bin/focus`, then verify the installed
  executable.
- Never claim the installed app was updated when `sudo` or another permission
  requirement blocked installation. Leave the exact install command ready for
  the user and verify it after they run it.
