#![allow(clippy::result_large_err)]

pub mod agent_api;
pub mod command;
pub mod config;
pub mod error;
pub mod export;
pub mod export3d;
pub mod i18n;
pub mod io;
pub mod library;
pub mod model;
pub mod netlist;
pub mod visual;

pub const APP_NAME: &str = "NihiPerfCAD";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PROJECT_SCHEMA_VERSION: u32 = 1;
pub const SETTING_SCHEMA_VERSION: u32 = 2;
pub const BOARD_SCHEMA_VERSION: u32 = 1;
pub const COMPONENT_SCHEMA_VERSION: u32 = 1;
