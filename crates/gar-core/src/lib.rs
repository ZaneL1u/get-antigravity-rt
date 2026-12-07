//! Shared core of Get Antigravity RT (GUI) and `gar` (CLI).

pub mod export;
pub mod google;
pub mod oauth;
pub mod quota;
pub mod service;
pub mod store;

pub use store::{Account, AccountStatus, Store};
