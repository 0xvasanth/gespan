//! Gespan's Toasty databases on SQLite or Postgres.
//!
//! A crate that owns tables implements [`DatabaseKind`] once per database and
//! gets [`open`] and the migration tooling ([`migrations`]) for every
//! [`Dialect`], with migrations kept per dialect in
//! `migrations/<kind>/<dialect>/`. `gespan-records` uses it today; core's own
//! kinds and a team server's can move onto it.
mod dialect;
mod error;
mod kind;
pub mod migrations;
mod open;

pub use dialect::Dialect;
pub use error::OrmError;
pub use kind::DatabaseKind;
pub use open::open;
