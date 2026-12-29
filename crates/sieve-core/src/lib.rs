pub const BUILD: &str = include_str!("../../../BUILD_NUMBER");
pub mod adblock;
pub mod config;
pub mod connect_proxy;
pub mod diag_archive;
pub mod diagnostics;
pub mod discord_bridge;
pub mod dns_server;
pub mod doh;
#[cfg(windows)]
pub mod engine;
pub mod gsb;
mod gsb_auto;
#[cfg(windows)]
pub mod ipc;
pub mod log_bus;
pub mod matcher;
pub mod net_protect;
pub mod paths;
pub mod process_tracker;
pub mod sni_proxy;
mod stagger;
pub mod strategies;
pub mod tls_parser;
pub mod upstream_tunnel;
pub mod virtual_lan;
#[cfg(windows)]
pub mod win_net;
