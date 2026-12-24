//! The automations: `/dashboard/{guild_id}/workflows` and
//! `/dashboard/{guild_id}/triggers`.
mod workflow_details;
mod workflow_switch;

pub use workflow_details::WorkflowDetails;
pub use workflow_switch::WorkflowSwitch;
