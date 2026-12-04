//! The fork review: the versions of a forked item as the UI shows them (ADR 0007, Forks and resolution).
//!
//! A review shows each head of a forked item with its fields that are not secret. The names of its secret fields are
//! listed with no value. Secret values never leave the core through this review, because the review is the
//! conservative default while the maintainer decides how secret values appear in it. The choice of a head is in the
//! facade (`facade/fork.rs`).

mod fields;
mod view;

pub(crate) use view::head_view;
pub use view::{FieldView, ForkHeadView, ForkKind, ForkReview, ForkSummary};
