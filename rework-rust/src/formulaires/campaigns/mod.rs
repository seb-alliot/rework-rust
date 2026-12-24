//! The campaigns: `/dashboard/{guild_id}/campaigns`.
mod campaign_details;
mod status_change;

pub use campaign_details::{CampaignAudience, CampaignDetails, free_step};
pub use status_change::StatusChange;
