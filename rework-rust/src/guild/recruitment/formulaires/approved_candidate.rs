//! `POST /dashboard/{guild_id}/recruitment/candidatures/{candidature_id}/approve`: the
//! Discord account of the candidate. The bot (`recruitment.ts`) writes it with who
//! approved, and opens the interview.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use entities_questionnaires::recruitment_candidature;
use form_shared::{leave_labels_to_page, name_field_as, settings_parts::field_text};

const EMPTY: &str = "dashboard.common_reason_fill_field";

#[form(schema = recruitment_candidature, fields = [discord_id])]
pub struct ApprovedCandidate;

impl ApprovedCandidate {
    pub const NAME: &'static str = "candidature";

    /// What the bot reads.
    pub fn body(&self) -> Value {
        json!({ "action": "approve", "discordUserId": field_text(&self.form, "discord_id") })
    }
}

impl RuniqueForm for ApprovedCandidate {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        name_field_as(form, "discord_id", "discordUserId");
        // An application may have none, but not an approved one.
        if let Some(account) = form.field_mut("discord_id") {
            account.set_required(true, Some(t(EMPTY).as_ref()));
        }
        // The page writes the hint.
        form.field_placeholder("discord_id", &t("dashboard.recruit_field_category_ph"))
            .field_attr("discord_id", "class", "rc-code")
            .field_attr("discord_id", "pattern", r".*\S.*")
            .field_attr("discord_id", "title", &t(EMPTY))
            .field_attr("discord_id", "autocomplete", "off")
            .field_attr("discord_id", "data-trimmed", "")
            .field_attr(
                "discord_id",
                "aria-describedby",
                "id_candidature-discordUserId-help",
            );
    }
}
