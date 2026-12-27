//! Tauri komutları.
//!
//! Her alt modül bir sorumluluk alanına karşılık gelir ve frontend'deki
//! `invoke("<modül>_<işlem>")` çağrılarıyla birebir eşleşir.

pub mod auth;
pub mod downloader;
pub mod installer;
pub mod instances;
pub mod java;
pub mod launcher;
pub mod loader;
pub mod modrinth;
pub mod settings;
pub mod updater;
pub mod versions;
