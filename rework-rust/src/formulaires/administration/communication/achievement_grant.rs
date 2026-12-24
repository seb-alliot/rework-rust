//! `POST /api/admin/achievements/grants`: gives an account an achievement. The
//! bot's route (`admin/achievements.ts`), which also refuses an account Discord
//! doesn't know and an achievement already held.
use runique::{prelude::*, translation::t};

use crate::{
    administration::show_as_id,
    user::rank_card_catalogue::{ACHIEVEMENTS, MANUAL},
};
use base::common::{web::sent_values::cut_text, writing::format::is_discord_id};
use entities::user_achievement;
use form_shared::{leave_labels_to_page, refuse, sent_in_camel_case};

const LONGEST_NOTE: usize = 300;
const ACCOUNT_INVALID: &str = "api.discord_id_invalid";
const NOT_GIVEN: &str = "api.achievement_not_manual";

#[form(schema = user_achievement, fields = [user_id, achievement_id, note])]
pub struct AchievementGrant;

impl AchievementGrant {
    /// Neither part of the key is in the address: `save` creates.
    pub const NAME: &'static str = "grant";
}

#[async_trait]
impl RuniqueForm for AchievementGrant {
    fn customize(form: &mut Forms) {
        for (name, why) in [("user_id", ACCOUNT_INVALID), ("achievement_id", NOT_GIVEN)] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
        show_as_id(form, "user_id");
        form.field_placeholder("user_id", "123456789012345678")
            .field_attr("user_id", "autocomplete", "off")
            .field_attr("user_id", "pattern", r"\s*[0-9]{17,20}\s*")
            .field_placeholder("note", &t("dashboard.cns_ach_note_ph"))
            .field_attr("note", "maxlength", &LONGEST_NOTE.to_string());
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        match name {
            "user_id" => is_discord_id(sent) || refuse(self.forms_mut(), name, ACCOUNT_INVALID),
            // The others are earned: nobody gives them.
            "achievement_id" => {
                ACHIEVEMENTS
                    .iter()
                    .any(|known| known.id == sent && known.metric == MANUAL)
                    || refuse(self.forms_mut(), name, NOT_GIVEN)
            }
            "note" => {
                let note = cut_text(sent, LONGEST_NOTE).to_string();
                self.add_value(name, &note);
                true
            }
            _ => true,
        }
    }
}
