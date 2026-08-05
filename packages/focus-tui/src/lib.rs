pub mod chromium;
pub mod cli;
pub mod config;
pub mod domain;
pub mod hosts;
pub mod model;
pub mod privilege;
pub mod schedule;
pub mod sync;
pub mod systemd;
pub mod tui;

#[cfg(test)]
#[path = "__tests__/focus.unit.spec.rs"]
mod focus_unit_spec;

#[cfg(test)]
#[path = "__tests__/systemd.integration.spec.rs"]
mod systemd_integration_spec;
