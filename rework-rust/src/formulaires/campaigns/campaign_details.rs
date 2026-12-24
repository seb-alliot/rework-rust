//! `POST /api/dashboard/guilds/{guild_id}/campaigns` and
//! `PATCH /api/dashboard/guilds/{guild_id}/campaigns/{campaign_id}`: a campaign
//! and whom it reaches (`guild::campaigns::changes::create`,
//! `guild::campaigns::changes::change`). Its steps, rows of `campaign_step`, are
//! read by the route.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    common::sent_values::cut,
    entities::campaign,
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case, texts_in},
};

/// Each text, and how long it may be.
const TEXTS: [(&str, usize); 3] = [("name", 120), ("description", 500), ("invite_code", 30)];
/// The roles and the servers of each list.
const MOST_IDS: usize = 50;

#[form(
    schema = campaign,
    fields = [
        name, description, start_at, audience_role_ids, audience_exclude_role_ids,
        audience_min_level, audience_min_tenure_days, audience_inactive_days, target_guild_ids,
        invite_code
    ]
)]
pub struct CampaignDetails;

impl CampaignDetails {
    pub const NAME: &'static str = "campaign";
}

#[async_trait]
impl RuniqueForm for CampaignDetails {
    fn customize(form: &mut Forms) {
        if let Some(name) = form.field_mut("name") {
            name.set_required(true, Some(&t("api.campaign_name_missing")));
        }
        for (name, longest) in TEXTS {
            form.field_attr(name, "maxlength", &longest.to_string());
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let text = TEXTS.into_iter().find(|(text, _)| *text == name);
        let kept = match (name, text) {
            (_, Some((_, longest))) => cut(sent, longest).to_string(),
            _ if sent.is_empty() => return true,
            ("audience_role_ids" | "audience_exclude_role_ids" | "target_guild_ids", _) => {
                let ids = texts_in(sent).into_iter();
                let ids: Vec<String> = ids
                    .filter(|id| !id.trim().is_empty())
                    .take(MOST_IDS)
                    .collect();
                json!(ids).to_string()
            }
            // 0 keeps everyone.
            ("audience_min_level" | "audience_min_tenure_days" | "audience_inactive_days", _) => {
                let limit = self.cleaned::<i32>(name).unwrap_or_default();
                limit.max(0).to_string()
            }
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}
