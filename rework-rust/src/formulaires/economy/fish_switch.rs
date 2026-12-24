//! `PATCH /api/dashboard/guilds/{guild_id}/economy/fish/{key}`: puts a fish in
//! the water or takes it out (`guild::economy::fish_changes::switch`).
use runique::prelude::*;

use crate::{entities::rpg_fish, formulaires::shared::leave_labels_to_page};

#[form(schema = rpg_fish, fields = [enabled])]
pub struct FishSwitch;

impl FishSwitch {
    pub const NAME: &'static str = "fish";
}

impl RuniqueForm for FishSwitch {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
    }
}
