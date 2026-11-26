#![forbid(unsafe_code)]
//! Session manager and the single API surface that the Betterm UI calls.
//!
//! The Tauri shell and any other front end call [`Betterm`] and nothing
//! below it. Every method is a placeholder that returns
//! [`CoreError::NotImplemented`] until its milestone.

mod error;
mod facade;
mod i18n;
mod session;

pub use error::CoreError;
pub use facade::Betterm;
pub use i18n::describe_sync_error;
pub use session::{SessionEvent, SessionId};
