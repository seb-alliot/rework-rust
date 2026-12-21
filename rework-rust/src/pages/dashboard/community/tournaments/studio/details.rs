//! What a tournament is, beside its format: its texts, its channel, who may
//! enter and who picks the winners. Once it runs, only the texts and the roles
//! that enter the results change; the bot checks what it is sent.
use runique::prelude::*;

use super::{
    super::{
        answer::Tournament,
        labels::{text_of, vote_duration},
    },
    phases::MOST_VOTE_CHOICES,
};
use crate::pages::dashboard::shared::{
    form_choices::{Choice, SelectOption, keeping},
    translated_texts::text,
};

const LONGEST_TITLE: u32 = 100;
const LONGEST_DESCRIPTION: u32 = 2000;
const MOST_PLACES: i64 = 1024;
const LARGEST_TEAM: i64 = 10;
const USUAL_TEAM: i64 = 2;
/// From a quarter of an hour to three days.
const VOTE_MINUTES: [i64; 9] = [15, 30, 60, 180, 360, 720, 1440, 2880, 4320];
/// A day, so that everyone has the time to come.
const USUAL_VOTE: i64 = 1440;
const MOST_VOTES_AT_ONCE: i64 = 10;
const USUAL_VOTES_AT_ONCE: i64 = 4;
const MOST_ROLES: usize = 10;

#[derive(Serialize)]
pub struct Details {
    writes: String,
    /// The fields sent as null when empty: a locked one is left as it was.
    nulls: String,
    save: String,
    after: String,
    title: String,
    description: String,
    channel_id: String,
    channels: Vec<Choice>,
    channel_hint: String,
    /// The message is on Discord.
    is_published: bool,
    places: i64,
    has_teams: bool,
    team_size: i64,
    scheduled_at: String,
    roles: Vec<Choice>,
    required_roles: Vec<String>,
    result_roles: Vec<String>,
    has_votes: bool,
    vote_durations: Vec<SelectOption>,
    votes_at_once: i64,
    votes_hint: String,
    lobby_too_big: String,
    limits: Limits,
}

#[derive(Serialize)]
struct Limits {
    title: u32,
    description: u32,
    places: i64,
    team: i64,
    votes: i64,
    roles: usize,
}

impl Details {
    pub fn of(
        saved: Option<&Tournament>,
        channels: Vec<Choice>,
        roles: Vec<Choice>,
        api: &str,
        close: &str,
    ) -> Self {
        let is_started = saved.is_some_and(|saved| saved.status.has_started());
        let is_published = saved.is_some_and(|saved| saved.message_id.is_some());
        let channel_id = saved.and_then(|saved| saved.channel_id.clone());
        let required_roles = saved
            .map(|saved| saved.required_role_ids.clone())
            .unwrap_or_default();
        let result_roles = saved
            .map(|saved| saved.result_role_ids.clone())
            .unwrap_or_default();
        let picked_roles: Vec<_> = required_roles
            .iter()
            .chain(&result_roles)
            .map(|id| Some(id.clone()))
            .collect();
        let vote_minutes = saved.map_or(0, |saved| saved.vote_minutes);
        let team_size = saved.map_or(1, |saved| saved.team_size);
        let picked_vote = if vote_minutes > 0 {
            vote_minutes
        } else {
            USUAL_VOTE
        };
        let mut nulls = Vec::new();
        if !is_published {
            nulls.push("channelId");
        }
        if !is_started {
            nulls.push("scheduledAt");
        }
        Self {
            writes: match saved {
                Some(saved) => format!("PATCH {api}/{}", saved.id),
                None => format!("POST {api}"),
            },
            nulls: nulls.join(" "),
            save: text(if saved.is_some() {
                "trn_btn_save"
            } else {
                "trn_btn_create"
            }),
            after: close.to_owned(),
            title: saved.map(|saved| saved.title.clone()).unwrap_or_default(),
            description: saved
                .map(|saved| saved.description.clone())
                .unwrap_or_default(),
            channels: keeping(channels, &[&channel_id], "#"),
            channel_id: channel_id.unwrap_or_default(),
            channel_hint: text(if is_published {
                "trn_channel_locked"
            } else {
                "trn_channel_hint"
            }),
            is_published,
            places: saved.map_or(0, |saved| saved.max_entrants),
            has_teams: team_size > 1,
            team_size: if team_size > 1 { team_size } else { USUAL_TEAM },
            scheduled_at: saved
                .and_then(|saved| saved.scheduled_at)
                .map(|date| date.to_rfc3339())
                .unwrap_or_default(),
            roles: keeping(roles, &picked_roles.iter().collect::<Vec<_>>(), "@"),
            required_roles,
            result_roles,
            has_votes: vote_minutes > 0,
            vote_durations: VOTE_MINUTES
                .into_iter()
                .map(|minutes| SelectOption {
                    value: minutes.to_string(),
                    label: vote_duration(minutes),
                    picked: minutes == picked_vote,
                })
                .collect(),
            votes_at_once: saved.map_or(USUAL_VOTES_AT_ONCE, |saved| saved.votes_at_once),
            votes_hint: format!(
                "{} {}",
                text("trn_votes_at_once_hint"),
                text("trn_votes_tip")
            ),
            lobby_too_big: text_of("trn_votes_lobby_too_big", &[("max", MOST_VOTE_CHOICES)]),
            limits: Limits {
                title: LONGEST_TITLE,
                description: LONGEST_DESCRIPTION,
                places: MOST_PLACES,
                team: LARGEST_TEAM,
                votes: MOST_VOTES_AT_ONCE,
                roles: MOST_ROLES,
            },
        }
    }
}
