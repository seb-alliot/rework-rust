//! `PATCH …/recruitment/candidatures/{id}`, `approve`: the Discord account of
//! the candidate. The bot's route (`recruitment.ts`), which also writes who
//! approved (`processed_by_user_id`).
use runique::{prelude::*, translation::t};

use crate::{
    entities::recruitment_candidature,
    formulaires::shared::{leave_labels_to_page, sent_as},
};

const EMPTY: &str = "dashboard.common_reason_fill_field";

#[form(schema = recruitment_candidature, fields = [discord_id])]
pub struct ApprovedCandidate;

impl ApprovedCandidate {
    /// `save` changes the application of the address, `{candidature_id}`.
    pub const NAME: &'static str = "candidature";
}

impl RuniqueForm for ApprovedCandidate {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_as(form, "discord_id", "discordUserId");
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
