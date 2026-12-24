//! `POST /api/dashboard/guilds/{guild_id}/clans` and
//! `PUT /api/dashboard/guilds/{guild_id}/clans/{clan_id}`: a clan
//! (`guild::clans::changes::create`, `guild::clans::changes::change`). What the
//! page leaves out is emptied.
use runique::{prelude::*, translation::t};

use crate::{
    entities::clan,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

#[form(schema = clan, fields = [role_id, name, description, general_channel_id, leader_role_id])]
pub struct ClanDetails;

impl ClanDetails {
    /// `save` changes the clan of the address, `{clan_id}`, when there is one.
    pub const NAME: &'static str = "clan";
}

impl RuniqueForm for ClanDetails {
    fn customize(form: &mut Forms) {
        for name in ["role_id", "name"] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t("api.clan_name_or_role_missing")));
            }
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }
}
