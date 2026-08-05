pub mod break_command;
mod break_service;
mod break_store;
pub mod breaks;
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

#[cfg(test)]
#[path = "__tests__/break.unit.spec.rs"]
mod break_unit_spec;

#[cfg(test)]
#[path = "__tests__/break.integration.spec.rs"]
mod break_integration_spec;
