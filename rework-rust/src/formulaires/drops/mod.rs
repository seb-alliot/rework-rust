//! The drops: `/dashboard/{guild_id}/drops`.
mod drop_kind_settings;
mod drops_editor;
mod drops_settings;

pub use drop_kind_settings::DropKindSettings;
pub use drops_editor::{
    ALL_SHARES, DropsEditor, ITEM_KIND, KINDS, MOST_ITEMS, SHARED_PART, item_field,
};
pub use drops_settings::DropsSettings;
