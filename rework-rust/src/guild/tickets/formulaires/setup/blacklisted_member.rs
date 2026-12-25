//! `POST /dashboard/{guild_id}/tickets/blacklist/new`: a member who may not open a ticket
//! any more. `guild::tickets::blacklist` asks Discord for their name, saves it, and holds
//! its own route to the same rules.
use runique::{prelude::*, translation::t};

use base::common::{web::sent_values::cut_text, writing::format::is_discord_id};
use entities_support::ticket_blacklist;
use form_shared::{
    leave_labels_to_page, refuse,
    sent_columns::as_typed,
    sent_in_camel_case,
    settings_parts::{field_text, toggle},
};

const LONGEST_REASON: usize = 500;

const MEMBER: &str = "user_id";
const REASON: &str = "reason";
const ALLOWS_REOPENING: &str = "allow_reopen";
/// How long it lasts: no column, the end of it is.
const DURATION: &str = "duration";
/// The number of days of the duration `custom`.
const CUSTOM_DAYS: &str = "customDays";

#[form(schema = ticket_blacklist, fields = [user_id, reason, allow_reopen])]
pub struct BlacklistedMember;

impl BlacklistedMember {
    pub const NAME: &'static str = "blacklisted";
    pub const INVALID_ID: &'static str = "api.discord_id_invalid";
    pub const LONGEST_DAYS: f64 = 3650.0;

    /// The reason `sent`, none for an empty one.
    pub fn reason_in(sent: &str) -> Option<String> {
        let reason = cut_text(sent, LONGEST_REASON);
        (!reason.is_empty()).then(|| reason.to_string())
    }

    pub fn user_id(&self) -> String {
        field_text(self.forms(), MEMBER).to_string()
    }

    pub fn reason(&self) -> Option<String> {
        Self::reason_in(field_text(self.forms(), REASON))
    }

    pub fn allows_reopening(&self) -> bool {
        self.cleaned(ALLOWS_REOPENING).unwrap_or_default()
    }

    /// How long it lasts, in days: `None` for ever.
    pub fn days(&self) -> Option<f64> {
        match field_text(self.forms(), DURATION) {
            "day" => Some(1.0),
            "week" => Some(7.0),
            "month" => Some(30.0),
            "custom" => self.cleaned(CUSTOM_DAYS),
            _ => None,
        }
    }
}

#[async_trait]
impl RuniqueForm for BlacklistedMember {
    fn customize(form: &mut Forms) {
        as_typed(form, &[MEMBER, REASON, DURATION]);
        form.field(&NumericField::float(CUSTOM_DAYS));
        toggle(form, ALLOWS_REOPENING);
        if let Some(member) = form.field_mut(MEMBER) {
            member.set_required(true, Some(t(Self::INVALID_ID).as_ref()));
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if name == MEMBER && !is_discord_id(field_text(self.forms(), name)) {
            return refuse(self.forms_mut(), name, Self::INVALID_ID);
        }
        true
    }
}
