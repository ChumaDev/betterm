#![forbid(unsafe_code)]
#![cfg_attr(test, allow(clippy::unwrap_used, clippy::expect_used))]
//! Sync server for Betterm.
//!
//! The server stores account records (the OPAQUE registration record, the
//! recovery authentication hash, and quota), session hashes, encrypted records,
//! headers, manifests, and sizes. It never receives the master password, a
//! value that can unwrap the vault, the Vault Key, the Recovery Key, or
//! plaintext items. The same code runs the hosted instance and self-hosted instances.
//!
//! This milestone serves only `GET /v1/health`. The account, sync, and recovery
//! routes arrive in M2 (see `docs/ARCHITECTURE.md` section 8).

pub mod bind;

use axum::{Json, Router, routing::get};
use serde::Serialize;

/// Builds the HTTP router. The only route is `GET /v1/health`.
pub fn router() -> Router {
    Router::new().route("/v1/health", get(health))
}

/// The body of `GET /v1/health`. It carries no version and no other field.
#[derive(Serialize)]
struct HealthBody {
    status: &'static str,
}

async fn health() -> Json<HealthBody> {
    Json(HealthBody { status: "ok" })
}
