//! `pdnsmith`: a command line client for the PowerDNS Authoritative HTTP API.

pub mod cli;
pub mod client;
mod commands;
pub mod config;
pub mod dns;
pub mod error;
pub mod models;
pub mod output;

pub use commands::run;
pub use error::{Error, Result};
