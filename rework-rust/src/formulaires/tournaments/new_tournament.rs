//! `POST /api/dashboard/guilds/{guild_id}/tournaments`: a tournament nobody
//! sees yet (`guild::tournaments::drafts::create`, which gives `id`, `guild_id`,
//! `created_by` and `phases`).
use std::ops::RangeInclusive;

use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::{
    common::{format::is_discord_id, sent_values::length},
    entities::tournament,
    formulaires::shared::{leave_labels_to_page, refuse, sent_in_camel_case},
};

const LONGEST_TITLE: usize = 100;
const LONGEST_DESCRIPTION: usize = 2000;
const MOST_ROLES: usize = 10;
/// How long a vote may last, in minutes.
const VOTE_MINUTES: [i32; 9] = [15, 30, 60, 180, 360, 720, 1440, 2880, 4320];

/// The numbers, with their limits and their usual value.
const NUMBERS: [(&str, RangeInclusive<i32>, &str); 3] = [
    // 0 for as many as want to play.
    ("max_entrants", 0..=1024, "0"),
    ("votes_at_once", 1..=10, "4"),
    ("team_size", 1..=10, "1"),
];

#[form(
    schema = tournament,
    fields = [
        title, description, channel_id, max_entrants, required_role_ids, result_role_ids,
        scheduled_at, vote_minutes, votes_at_once, team_size
    ]
)]
pub struct NewTournament;

impl NewTournament {
    pub const NAME: &'static str = "new_tournament";
}

#[async_trait]
impl RuniqueForm for NewTournament {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(title) = form.field_mut("title") {
            let why = t("api.tournament_title_missing");
            title.set_required(true, Some(why.as_ref()));
        }
        for name in ["description", "vote_minutes"] {
            form.field_required(name, false);
        }
        for (name, _, usual) in NUMBERS {
            if let Some(field) = form.field_mut(name) {
                field.set_required(false, None);
                field.set_value(usual);
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        if let Some((_, limits, _)) = NUMBERS.iter().find(|(number, ..)| *number == name) {
            let number = self.cleaned::<i32>(name).unwrap_or_default();
            let number = number.clamp(*limits.start(), *limits.end());
            self.add_value(name, &number.to_string());
            return true;
        }
        match name {
            "title" | "description" => {
                let (longest, why) = if name == "title" {
                    (LONGEST_TITLE, "api.tournament_title_too_long")
                } else {
                    (LONGEST_DESCRIPTION, "api.tournament_description_too_long")
                };
                let text = self.cleaned::<String>(name).unwrap_or_default();
                return length(&text) <= longest || refuse(&mut self.form, name, why);
            }
            "required_role_ids" | "result_role_ids" => {
                let mut roles = self.cleaned::<Vec<String>>(name).unwrap_or_default();
                let mut known = HashSet::new();
                roles.retain(|role_id| is_discord_id(role_id) && known.insert(role_id.clone()));
                roles.truncate(MOST_ROLES);
                self.add_value(name, &json!(roles).to_string());
            }
            // Without a vote, the staff enters the results.
            "vote_minutes" => {
                let minutes = self.cleaned::<i32>(name);
                if minutes.is_none_or(|minutes| !VOTE_MINUTES.contains(&minutes)) {
                    self.add_value(name, "0");
                }
            }
            _ => {}
        }
        true
    }
}
