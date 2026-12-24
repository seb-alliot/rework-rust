//! `POST /api/dashboard/guilds/{guild_id}/lotteries` and
//! `PUT /api/dashboard/guilds/{guild_id}/lotteries/{lottery_id}`: a lottery
//! nobody reads yet (`guild::lotteries::drafts::create`,
//! `guild::lotteries::drafts::change`). The handler checks `offers`, `prizes`
//! and `appearance` (`guild::lotteries::stored`), and gives them with
//! `add_value`.
//!
//! The refusals are the codes the route answers with, such as `lot_bad_title`.
use chrono::TimeDelta;
use runique::prelude::{serde_json::json, *};

use crate::{
    common::{db::now, sent_values::length},
    entities::lottery,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case},
};

const BAD_TITLE: &str = "lot_bad_title";
const MOST_ROLES: usize = 10;
/// From now to the draw, in minutes.
const SOONEST: i64 = 5;
const LATEST: i64 = 90 * 24 * 60;

#[form(
    schema = lottery,
    fields = [
        title, description, ends_at, max_tickets_per_member, max_tickets, required_role_ids,
        channel_id, request_channel_id, wheel_animation
    ]
)]
pub struct LotteryDetails;

impl LotteryDetails {
    /// `{lottery_id}` of the address names the row to change.
    pub const NAME: &'static str = "lottery";
}

#[async_trait]
impl RuniqueForm for LotteryDetails {
    fn customize(form: &mut Forms) {
        // 0 for as many tickets as they like.
        let bad = "lot_bad_max_tickets";
        form.field(
            &NumericField::integer("max_tickets_per_member")
                .min_i64(0, bad)
                .max_i64(10_000, bad),
        );
        let bad = "lot_bad_max_total";
        form.field(
            &NumericField::integer("max_tickets")
                .min_i64(1, bad)
                .max_i64(1_000_000, bad),
        );
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        form.field_required("description", false);
        // A lottery whose roles aren't sent asks for none.
        if let Some(roles) = form.field_mut("required_role_ids") {
            roles.set_value("[]");
        }
        for (name, code) in [
            ("title", BAD_TITLE),
            ("ends_at", "lot_bad_end_date"),
            ("max_tickets_per_member", "lot_bad_max_tickets"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(code));
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let refused = match name {
            "title" => {
                let title = self.cleaned::<String>(name).unwrap_or_default();
                (length(&title) > 80).then_some(BAD_TITLE)
            }
            "description" => {
                let description = self.cleaned::<String>(name).unwrap_or_default();
                (length(&description) > 1000).then_some("lot_bad_description")
            }
            // Far enough for members to see it.
            "ends_at" => {
                let left = self.cleaned::<NaiveDateTime>(name).map(|date| date - now());
                if left < Some(TimeDelta::minutes(SOONEST)) {
                    Some("lot_end_too_soon")
                } else if left > Some(TimeDelta::minutes(LATEST)) {
                    Some("lot_end_too_far")
                } else {
                    None
                }
            }
            "required_role_ids" => {
                let mut seen = HashSet::new();
                let roles = self.cleaned::<Vec<String>>(name).map(|mut roles| {
                    roles.retain(|id| seen.insert(id.clone()));
                    roles
                });
                match roles {
                    Some(roles) if roles.len() <= MOST_ROLES && !seen.contains("") => {
                        self.add_value(name, &json!(roles).to_string());
                        None
                    }
                    _ => Some("lot_bad_required_roles"),
                }
            }
            _ => None,
        };
        refused.is_none_or(|code| refuse_saying(self.forms_mut(), name, code.to_string()))
    }
}
