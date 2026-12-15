//! Teleprompter: a desktop prompter that stays out of screen shares.
//!
//! Domain logic (`script`, `reading`, `settings`) has no egui dependency, so it can be
//! tested in isolation. `persist` loads and saves settings, `ui` is a thin egui layer
//! over the domain, and `app` wires everything together.

pub mod app;
pub mod persist;
pub mod reading;
pub mod script;
pub mod settings;
pub mod ui;
