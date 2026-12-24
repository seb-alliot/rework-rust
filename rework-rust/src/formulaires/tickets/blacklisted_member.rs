//! `POST /api/dashboard/guilds/{guild_id}/tickets/blacklist`: who can no longer
//! open a ticket (`guild::tickets::blacklist::add`, which gives `guild_id`, the
//! name of the member, who keeps them out and, from `durationDays`, the end).
use runique::{prelude::*, translation::t};

use crate::{
    common::{format::is_discord_id, sent_values::cut},
    entities::ticket_blacklist,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const LONGEST_REASON: usize = 500;
const INVALID_ID: &str = "api.discord_id_invalid";

#[form(schema = ticket_blacklist, fields = [user_id, reason, allow_reopen])]
pub struct BlacklistedMember;

impl BlacklistedMember {
    pub const NAME: &'static str = "blacklisted";
}

#[async_trait]
impl RuniqueForm for BlacklistedMember {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(member) = form.field_mut("user_id") {
            member.set_required(true, Some(t(INVALID_ID).as_ref()));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.cleaned::<String>(name).unwrap_or_default();
        match name {
            "user_id" if !is_discord_id(&sent) => refuse(&mut self.form, name, INVALID_ID),
            "reason" => {
                self.add_value(name, cut(&sent, LONGEST_REASON));
                true
            }
            _ => true,
        }
    }
}
