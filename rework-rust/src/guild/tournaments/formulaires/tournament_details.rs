//! `POST /dashboard/{guild_id}/tournaments/add` and `…/{tournament_id}/save`: what the
//! studio says of a tournament. `guild::tournaments::drafts` saves a new one, and holds its
//! own route to the same rules; the bot saves the others, whose message it draws again.
use std::ops::RangeInclusive;

use chrono::NaiveDateTime;
use runique::{
    prelude::{
        serde_json::{self, Map, Value, json},
        *,
    },
    translation::t,
};

use super::sheet_parts::time_in;
use base::common::{web::sent_values::length, writing::format::is_discord_id};
use entities_community_life::tournament;
use form_shared::{
    leave_labels_to_page, refuse,
    sent_columns::{as_list, as_typed, listed, words_or_none},
    sent_in_camel_case,
    settings_parts::field_text,
};

const LONGEST_TITLE: usize = 100;
const LONGEST_DESCRIPTION: usize = 2000;
const MOST_ROLES: usize = 10;
/// How long a vote may last, in minutes.
const VOTE_DURATIONS: [i32; 9] = [15, 30, 60, 180, 360, 720, 1440, 2880, 4320];

const TITLE: &str = "title";
const DESCRIPTION: &str = "description";
const CHANNEL: &str = "channel_id";
const SCHEDULED_AT: &str = "scheduled_at";
/// The format, which the script of the studio writes in JSON.
const PHASES: &str = "phases";
const REQUIRED_ROLES: &str = "required_role_ids";
const RESULT_ROLES: &str = "result_role_ids";
const PLACES: &str = "max_entrants";
const VOTE_MINUTES: &str = "vote_minutes";
const VOTES_AT_ONCE: &str = "votes_at_once";
const TEAM_SIZE: &str = "team_size";

/// The numbers, and what the page and the bot call them.
const NUMBERS: [(&str, &str); 4] = [
    (PLACES, "maxEntrants"),
    (TEAM_SIZE, "teamSize"),
    (VOTE_MINUTES, "voteMinutes"),
    (VOTES_AT_ONCE, "votesAtOnce"),
];

#[form(
    schema = tournament,
    fields = [
        title, description, channel_id, max_entrants, team_size, scheduled_at,
        required_role_ids, result_role_ids, vote_minutes, votes_at_once, phases
    ]
)]
pub struct TournamentDetails;

/// The rules of each value, whichever way it was sent.
impl TournamentDetails {
    pub const NAME: &'static str = "tournament";
    const NEEDS_TITLE: &'static str = "api.tournament_title_missing";

    /// Why the title is refused.
    pub fn title_refusal(title: &str) -> Option<&'static str> {
        if title.is_empty() {
            Some(Self::NEEDS_TITLE)
        } else {
            (length(title) > LONGEST_TITLE).then_some("api.tournament_title_too_long")
        }
    }

    /// Why the description is refused.
    pub fn description_refusal(description: &str) -> Option<&'static str> {
        let is_too_long = length(description) > LONGEST_DESCRIPTION;
        is_too_long.then_some("api.tournament_description_too_long")
    }

    /// The roles kept among those `sent`, each once.
    pub fn roles_among<'a>(sent: impl Iterator<Item = &'a str>) -> Vec<String> {
        let mut roles: Vec<String> = Vec::new();
        for id in sent {
            if is_discord_id(id) && roles.iter().all(|kept| kept != id) {
                roles.push(id.to_string());
            }
        }
        roles.truncate(MOST_ROLES);
        roles
    }

    /// 0 for as many as want to play.
    pub fn places_in(sent: Option<f64>) -> i32 {
        whole_number_within(sent, 0..=1024, 0)
    }

    /// 1 when each plays alone.
    pub fn team_size_in(sent: Option<f64>) -> i32 {
        whole_number_within(sent, 1..=10, 1)
    }

    pub fn votes_at_once_in(sent: Option<f64>) -> i32 {
        whole_number_within(sent, 1..=10, 4)
    }

    /// 0 without a vote: the staff enters the results.
    pub fn vote_minutes_in(sent: Option<f64>) -> i32 {
        let known = |minutes: &i32| sent == Some(f64::from(*minutes));
        VOTE_DURATIONS.into_iter().find(known).unwrap_or_default()
    }
}

impl TournamentDetails {
    /// Brings the numbers sent within their limits, before their fields refuse them. What
    /// isn't a number stays as it is. After `request.form`.
    pub fn with_numbers_in_limits(&mut self) {
        for (column, _) in NUMBERS {
            let sent = self.number(column);
            if sent.is_none() {
                continue;
            }
            let kept = match column {
                PLACES => Self::places_in(sent),
                TEAM_SIZE => Self::team_size_in(sent),
                VOTE_MINUTES => Self::vote_minutes_in(sent),
                _ => Self::votes_at_once_in(sent),
            };
            self.add_value(column, &kept.to_string());
        }
    }

    /// When it should start, on the clock of the server.
    pub fn scheduled_at(&self) -> Option<NaiveDateTime> {
        time_in(self.forms(), SCHEDULED_AT)
    }

    pub fn channel_id(&self) -> Option<String> {
        words_or_none(self.forms(), CHANNEL)
    }

    /// The format, `None` when it can't be read.
    pub fn phases(&self) -> Option<Value> {
        serde_json::from_str(field_text(self.forms(), PHASES)).ok()
    }

    fn number(&self, column: &str) -> Option<f64> {
        let number = field_text(self.forms(), column).replace(',', ".");
        let number = number.parse::<f64>().ok();
        number.filter(|number| number.is_finite())
    }

    fn roles(&self, column: &str) -> Vec<String> {
        let sent = listed(self.forms(), column);
        Self::roles_among(sent.iter().map(String::as_str))
    }

    /// A new tournament, but its channel and its format, which `guild` checks.
    /// `scheduled_at` is in UTC.
    pub fn new_row(&self, scheduled_at: Option<NaiveDateTime>) -> tournament::ActiveModel {
        let text = |column| field_text(self.forms(), column).to_string();
        tournament::ActiveModel {
            title: Set(text(TITLE)),
            description: Set(text(DESCRIPTION)),
            max_entrants: Set(Self::places_in(self.number(PLACES))),
            required_role_ids: Set(Some(self.roles(REQUIRED_ROLES))),
            result_role_ids: Set(Some(self.roles(RESULT_ROLES))),
            scheduled_at: Set(scheduled_at),
            vote_minutes: Set(Self::vote_minutes_in(self.number(VOTE_MINUTES))),
            votes_at_once: Set(Self::votes_at_once_in(self.number(VOTES_AT_ONCE))),
            team_size: Set(Self::team_size_in(self.number(TEAM_SIZE))),
            ..<tournament::ActiveModel as Default>::default()
        }
    }

    /// What the bot changes. `sent`: every field that came. Those the page locked didn't,
    /// and stay as they were.
    pub fn body(&self, sent: &StrMap, scheduled_at: Option<DateTime<Utc>>) -> Value {
        let mut body = Map::new();
        let mut put = |name: &str, value: Value| body.insert(name.to_string(), value);
        put(TITLE, json!(field_text(self.forms(), TITLE)));
        put(DESCRIPTION, json!(field_text(self.forms(), DESCRIPTION)));
        put("resultRoleIds", json!(self.roles(RESULT_ROLES)));
        if let Some(phases) = self.phases() {
            put(PHASES, phases);
        }
        if sent.contains_key("channelId") {
            put("channelId", json!(self.channel_id()));
        }
        // Always there until it starts: an empty list of roles isn't sent at all.
        if sent.contains_key("maxEntrants") {
            put("scheduledAt", json!(scheduled_at));
            put("requiredRoleIds", json!(self.roles(REQUIRED_ROLES)));
            // Each plays alone and the staff enters the results, unless said below.
            put("teamSize", json!(1));
            put("voteMinutes", json!(0));
        }
        for (column, name) in NUMBERS {
            if let Some(number) = self.number(column) {
                put(name, json!(number as i64));
            }
        }
        Value::Object(body)
    }
}

/// A whole number brought back within `limits`, `usual` for anything else.
fn whole_number_within(sent: Option<f64>, limits: RangeInclusive<i32>, usual: i32) -> i32 {
    let sent = sent.filter(|number| number.fract() == 0.0);
    sent.map_or(usual, |number| {
        (number as i32).clamp(*limits.start(), *limits.end())
    })
}

#[async_trait]
impl RuniqueForm for TournamentDetails {
    // Drawn by the page: its lists keep what is saved, even gone from Discord.
    fn customize(form: &mut Forms) {
        as_typed(form, &[TITLE, DESCRIPTION, CHANNEL, SCHEDULED_AT, PHASES]);
        as_typed(form, &[REQUIRED_ROLES, RESULT_ROLES]);
        for (column, _) in NUMBERS {
            form.field_required(column, false);
            // One that isn't sent stays empty: the bot then leaves it as it is.
            if let Some(field) = form.field_mut(column) {
                field.set_value("");
            }
        }
        if let Some(title) = form.field_mut(TITLE) {
            title.set_required(true, Some(t(Self::NEEDS_TITLE).as_ref()));
        }
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = field_text(self.forms(), name);
        let refusal = match name {
            TITLE => Self::title_refusal(sent),
            DESCRIPTION => Self::description_refusal(sent),
            _ => None,
        };
        if let Some(why) = refusal {
            return refuse(self.forms_mut(), name, why);
        }
        // Runique refuses what doesn't read as the column: a date or a format that is
        // wrong counts for none.
        match name {
            REQUIRED_ROLES | RESULT_ROLES => as_list(self.forms_mut(), name),
            SCHEDULED_AT if self.scheduled_at().is_none() => {
                self.add_value(name, "");
            }
            PHASES if self.phases().is_none() => {
                self.add_value(name, "");
            }
            _ => {}
        }
        true
    }
}
