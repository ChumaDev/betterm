//! Item content (ARCHITECTURE section 7.3).
//!
//! Non-secret fields form the in-memory index. Secret fields use the secret
//! types of `betterm_secret`. A struct with a secret field derives neither
//! `Debug`, `Clone`, nor `PartialEq`, and it has no serde impls. Its `Debug`
//! lists the non-secret fields only. The secret fields are read through
//! `expose_secret` in the record encoder alone (M1), never in this module.
//!
//! The item id and the item type belong to this crate. They are written into
//! the encrypted payload only, never into the sync envelope (ADR 0007, Record
//! format).
//!
//! `Snippet` and `PortForward` are milestone M2 (v0.2). They are modeled now
//! so that the record format covers every item type from the start.

mod extras;
mod hosts;
mod ids;
#[cfg(test)]
mod tests;

pub use extras::{ForwardKind, PortForward, Setting, Snippet};
pub use hosts::{Group, Host, HostAuth, Identity, KnownHost, SshKey};
pub use ids::{ItemId, ItemType};
