//! The versions of the welcome tried against each other:
//! `/dashboard/{guild_id}/welcome`.
mod experiment_details;
mod shipped_version;

pub use experiment_details::ExperimentDetails;
pub use shipped_version::ShippedVersion;
