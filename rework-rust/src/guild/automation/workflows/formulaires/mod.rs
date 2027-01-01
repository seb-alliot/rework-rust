//! The automations: `/dashboard/{guild_id}/workflows` and
//! `/dashboard/{guild_id}/triggers`.
mod saved_in_editor;

pub use saved_in_editor::{SavedInEditor, Warning, save_in_editor};
