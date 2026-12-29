//! The reputation: `/dashboard/{guild_id}/reputation`.
mod member_points;
mod reputation_settings;
mod tier_editor;

use runique::prelude::StatusCode;

use base_web::response::Failure;

pub use member_points::{MemberReset, PointsAdjustment};
pub use reputation_settings::{ReputationSettings, emoji_key};
pub use tier_editor::TierEditor;

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}
