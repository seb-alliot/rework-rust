//! The drops: `/dashboard/{guild_id}/drops`.
mod drops_editor;

pub use drops_editor::{
    ALL_SHARES, DropsEditor, ITEM_KIND, KINDS, MOST_ITEMS, SHARED_PART, item_field,
};
