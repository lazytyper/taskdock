//! TaskDock – Bibliothekswurzel.
//!
//! `core`, `db` und `error` sind frei von Tauri und werden auch ohne das Feature
//! `desktop` gebaut und getestet. `commands` und die App-Shell (`run`) existieren
//! nur mit `desktop`.

pub mod core;
pub mod db;
pub mod error;

#[cfg(feature = "desktop")]
mod commands;
#[cfg(feature = "desktop")]
mod desktop;
#[cfg(feature = "desktop")]
mod events;

#[cfg(feature = "desktop")]
pub use desktop::run;
