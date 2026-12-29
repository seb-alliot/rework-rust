//! The accounts a server follows: `/dashboard/{guild_id}/social-networks`.
mod follow_settings;
mod hugging_face_follow;

pub use follow_settings::FollowSettings;
pub use hugging_face_follow::{AUTHOR, DATASET, HuggingFaceFollow, SPACE};
