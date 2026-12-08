//! NFreeVo project file (SQLite) and the services that work on it.
//!
//! Every function takes a `&Connection` from [`db::connect_db`]. Offsets are
//! code points, as stored in the database.

pub mod advanced;
pub mod analysis;
pub mod cases;
pub mod classification;
pub mod annotations;
pub mod codebook;
pub mod coding;
pub mod db;
pub mod documents;
pub mod error;
pub mod export;
pub mod folders;
pub mod framework;
pub mod history;
pub mod import;
pub mod memos;
pub mod project;
pub mod query;
pub mod view;

pub use error::{Error, Result};
pub use rusqlite;
pub use nfreevo_core as core;
