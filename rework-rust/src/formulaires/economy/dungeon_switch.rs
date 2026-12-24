//! `PATCH /api/dashboard/guilds/{guild_id}/economy/dungeons/{dungeon_id}`:
//! opens or closes a dungeon (`guild::economy::dungeon_changes::switch`).
use runique::prelude::*;

use crate::{entities::rpg_dungeon, formulaires::shared::leave_labels_to_page};

#[form(schema = rpg_dungeon, fields = [enabled])]
pub struct DungeonSwitch;

impl DungeonSwitch {
    /// `{dungeon_id}` of the address names the row to change.
    pub const NAME: &'static str = "dungeon";
}

impl RuniqueForm for DungeonSwitch {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
    }
}
