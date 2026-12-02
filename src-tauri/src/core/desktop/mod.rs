//! Reine (tauri-freie) Logik der Desktop-Integration: Plattformerkennung, Fenstergeometrie,
//! Tastenkürzel und CLI-Flags. Die Tauri-Anbindung liegt in `crate::desktop`.

pub mod capabilities;
pub mod cli;
pub mod geometry;
pub mod shortcuts;
pub mod status;
pub mod webview_compat;
pub mod window_settings;
