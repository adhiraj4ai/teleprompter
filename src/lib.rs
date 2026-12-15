//! Teleprompter: a desktop prompter that stays out of screen shares.
//!
//! Domain logic (`script`, and later `reading`, `settings`, `hotkeys`) has no
//! egui dependency, so it can be tested in isolation. `ui` is a thin egui layer
//! over it, `platform` hides OS specifics, and `app` wires everything together.

pub mod app;
pub mod reading;
pub mod script;
pub mod settings;
pub mod ui;
