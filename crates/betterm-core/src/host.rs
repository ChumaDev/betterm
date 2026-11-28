//! Hosts: the input and view types of the UI, and their conversion to and from the vault records (ADR 0002).
//!
//! A host is stored in the vault. This module builds the vault records from the input and reads them back as a view.
//! The password of a host is a [`SecretString`] from input to vault to connect, and no copy of it is made on the way.
//!
//! A key login is stored in its own `SshKey` record, and the host refers to that record by id. The PEM and the
//! passphrase live in the key record only. A group name is stored in a `Group` record, and the host refers to it by
//! id. Connecting loads the key record for one login, and the secret values leave the session with that login.
//!
//! The functions here build records and read views. They do not write: the facade writes the records under the
//! vault lock, so a refused input writes nothing.

mod auth;
mod connect;
mod input;
mod records;
mod view;
mod wire;

#[cfg(test)]
mod tests;

pub use auth::{AuthKind, HostAuth};
pub(crate) use connect::login_options;
pub use input::HostInput;
pub(crate) use records::{HostRecords, host_records, item_id};
pub use view::HostView;
pub(crate) use view::{group_names, host_view, host_views};
