//! The fields of one item body that the fork review shows. The non-secret fields are copied as text. A secret field is
//! named, and its value is not read: this file never calls `expose_secret`, so no secret value reaches the review.

use core::fmt::Write;

use betterm_vault::{
    ForwardKind, Group, Host, HostAuth, Identity, Item, ItemId, KnownHost, PortForward, Setting,
    Snippet, SshKey,
};
use uuid::Uuid;

use super::view::FieldView;

/// The fields of one body: the fields that are not secret, and the names of the secret fields it holds.
pub(super) struct Fields {
    pub(super) plain: Vec<FieldView>,
    pub(super) secret: Vec<&'static str>,
}

/// The fields of an item body, split into the plain ones and the names of the secret ones.
pub(super) fn fields_of(item: &Item) -> Fields {
    match item {
        Item::Group(group) => group_fields(group),
        Item::Host(host) => host_fields(host),
        Item::Identity(identity) => identity_fields(identity),
        Item::SshKey(key) => ssh_key_fields(key),
        Item::Snippet(snippet) => snippet_fields(snippet),
        Item::KnownHost(known) => known_host_fields(known),
        Item::PortForward(forward) => forward_fields(forward),
        Item::Setting(setting) => setting_fields(setting),
    }
}

fn group_fields(group: &Group) -> Fields {
    plain_only(vec![field("name", &group.name)])
}

fn host_fields(host: &Host) -> Fields {
    let mut plain = vec![
        field("name", &host.name),
        field("hostname", &host.hostname),
        field("port", host.port),
        field("tags", host.tags.join(", ")),
    ];
    if let Some(username) = &host.username {
        plain.push(field("username", username));
    }
    if let Some(group) = host.group {
        plain.push(field("group", uuid(group)));
    }
    let (kind, secret) = match &host.auth {
        HostAuth::Prompt => ("prompt", Vec::new()),
        HostAuth::Agent => ("agent", Vec::new()),
        HostAuth::Password(_) => ("password", vec!["password"]),
        HostAuth::Key(key) => {
            plain.push(field("key", uuid(*key)));
            ("key", Vec::new())
        }
    };
    plain.push(field("auth", kind));
    Fields { plain, secret }
}

fn identity_fields(identity: &Identity) -> Fields {
    let mut plain = vec![
        field("label", &identity.label),
        field("username", &identity.username),
    ];
    if let Some(key) = identity.ssh_key {
        plain.push(field("ssh_key", uuid(key)));
    }
    let secret = if identity.password.is_some() {
        vec!["password"]
    } else {
        Vec::new()
    };
    Fields { plain, secret }
}

fn ssh_key_fields(key: &SshKey) -> Fields {
    let mut secret = vec!["pem"];
    if key.passphrase.is_some() {
        secret.push("passphrase");
    }
    Fields {
        plain: vec![field("name", &key.name)],
        secret,
    }
}

fn snippet_fields(snippet: &Snippet) -> Fields {
    let mut plain = vec![
        field("name", &snippet.name),
        field("tags", snippet.tags.join(", ")),
    ];
    if let Some(group) = snippet.group {
        plain.push(field("group", uuid(group)));
    }
    Fields {
        plain,
        secret: vec!["body"],
    }
}

fn known_host_fields(known: &KnownHost) -> Fields {
    let mut plain = vec![
        field("hostname", &known.hostname),
        field("port", known.port),
        field("algorithm", &known.algorithm),
        field("public_key", hex(&known.public_key)),
        field("fingerprint", &known.fingerprint),
        field("first_seen", known.first_seen),
        field("last_verified", known.last_verified),
    ];
    if let Some(replaced) = known.replaced_at {
        plain.push(field("replaced_at", replaced));
    }
    plain_only(plain)
}

fn forward_fields(forward: &PortForward) -> Fields {
    let kind = match forward.kind {
        ForwardKind::Local => "local",
        ForwardKind::Remote => "remote",
    };
    plain_only(vec![
        field("label", &forward.label),
        field("host", uuid(forward.host)),
        field("kind", kind),
        field("bind_address", &forward.bind_address),
        field("bind_port", forward.bind_port),
        field("target_host", &forward.target_host),
        field("target_port", forward.target_port),
    ])
}

fn setting_fields(setting: &Setting) -> Fields {
    plain_only(vec![
        field("key", &setting.key),
        field("value", &setting.value),
    ])
}

fn plain_only(plain: Vec<FieldView>) -> Fields {
    Fields {
        plain,
        secret: Vec::new(),
    }
}

fn field(name: &str, value: impl ToString) -> FieldView {
    FieldView {
        name: name.to_owned(),
        value: value.to_string(),
    }
}

/// An item id as a UUID string, the form the UI uses for every id.
fn uuid(id: ItemId) -> String {
    Uuid::from_bytes(id.0).to_string()
}

/// Lowercase hex of a byte field, for a field that is binary (the public key of a known host).
fn hex(bytes: &[u8]) -> String {
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        // Writing to a String never fails, so the result is not checked.
        let _ = write!(text, "{byte:02x}");
    }
    text
}
