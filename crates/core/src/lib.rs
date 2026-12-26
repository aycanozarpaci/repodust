//! The core of RepoDust: finds developer leftovers, classifies them and removes them safely.
//!
//! The flow: [`scan`] walks the disk and collects folders that match a rule, [`classify`] decides
//! whether removing each one is safe, and [`clean`] repeats the same checks right before deleting.
//! The interface and the command line use nothing but these modules.

pub mod caches;
pub mod classify;
pub mod clean;
pub mod docker;
pub mod git;
pub mod guard;
pub mod history;
pub mod listing;
pub mod measure;
pub mod model;
mod mounts;
pub mod paths;
pub mod rules;
pub mod scan;

pub use model::*;
