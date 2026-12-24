//! `PATCH /api/dashboard/guilds/{guild_id}/economy/monsters/{monster_id}`: puts
//! a monster in the game or takes it out
//! (`guild::economy::monster_changes::switch`).
use runique::prelude::*;

use crate::{entities::rpg_monster, formulaires::shared::leave_labels_to_page};

#[form(schema = rpg_monster, fields = [enabled])]
pub struct MonsterSwitch;

impl MonsterSwitch {
    /// The address may name a shipped monster, that nobody writes: the handler
    /// gives the key of the server's own.
    pub const NAME: &'static str = "own_monster";
}

impl RuniqueForm for MonsterSwitch {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
    }
}
