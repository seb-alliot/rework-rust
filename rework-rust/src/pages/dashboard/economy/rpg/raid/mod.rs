//! The boss of the week, that each team of the server fights on its own.
mod boss;
mod results;
mod settings;

use runique::prelude::*;

use self::{
    boss::{Card, Form},
    results::{Live, Past, Recap},
    settings::SettingsForm,
};
use super::Known;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_economy::raids::raid;
use tools::{
    answers::route_answers::read_answer,
    forms::form_choices::Choice,
    writing::translated_texts::{day_and_time, text_with},
};

pub use self::settings::Settings;

/// `/economy/raid`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    bosses: Vec<Boss>,
    /// Those a boss can have.
    spells: Vec<Spell>,
    state: State,
    /// Of the last raid, unless one is open.
    recap: Option<Ended>,
    /// From the most recent.
    history: Vec<Closed>,
}

#[derive(Deserialize)]
struct Boss {
    id: String,
    name: String,
    description: String,
    emoji: String,
    level: i64,
    attack: i64,
    defense: i64,
    speed: i64,
    /// Off, it is never drawn.
    enabled: bool,
    #[serde(default)]
    spells: Vec<Spell>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Spell {
    id: String,
    name: String,
    #[serde(default)]
    description: String,
    icon: String,
    cooldown_turns: i64,
    /// Out of 1: it waits for the boss to be that weak.
    trigger_below_health: Option<f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct State {
    open: Option<Open>,
    next_opens_at: Option<DateTime<Utc>>,
    #[serde(default)]
    teams: Vec<Team>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Open {
    boss_name: String,
    boss_emoji: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Team {
    team_name: String,
    total_health: i64,
    remaining_health: i64,
}

#[derive(Deserialize)]
struct Ended {
    raid: Resolved,
    teams: Vec<Team>,
    strikers: Vec<Striker>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Resolved {
    id: String,
    boss_name: String,
    boss_emoji: String,
    resolved_at: DateTime<Utc>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Striker {
    display_name: String,
    damage: i64,
    assaults: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Closed {
    id: String,
    boss_name: String,
    boss_emoji: String,
    opens_at: DateTime<Utc>,
    resolved_at: Option<DateTime<Utc>>,
    teams: Vec<Fate>,
}

#[derive(Deserialize)]
struct Fate {
    defeated: bool,
}

#[derive(Serialize)]
pub struct RaidTab<'a> {
    settings: SettingsForm<'a>,
    live: Option<Live<'a>>,
    /// When it opens by itself.
    next: Option<String>,
    history: Vec<Past<'a>>,
    recap: Option<Recap<'a>>,
    bosses: Vec<Card<'a>>,
    /// Puts back those every server starts with.
    restores: String,
    form: Option<Form<'a>>,
}

/// What this tab reads.
pub struct Read {
    answer: Answer,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
}

impl Read {
    pub async fn of(visit: &Visit) -> Option<Self> {
        let (answer, channels, roles) = tokio::join!(
            read_answer(raid::read(
                visit.engine(),
                visit.member.clone(),
                visit.request_to("/economy/raid"),
            )),
            server_choices::writable_channels(visit),
            server_choices::roles(visit),
        );
        Some(Self {
            answer: answer?,
            channels: channels.unwrap_or_default(),
            roles: roles.unwrap_or_default(),
        })
    }
}

impl<'a> RaidTab<'a> {
    pub fn of(read: &'a Read, known: &Known<'a>) -> Self {
        let answer = &read.answer;
        let is_open = answer.state.open.is_some();
        let next = answer
            .state
            .next_opens_at
            .filter(|_| !is_open && known.config.raid.raid_auto_schedule)
            .map(|date| {
                text_with(
                    "eco_raid_next_opening",
                    &[("date", &day_and_time(&date, &known.zone))],
                )
            });
        let shown_in_full = answer.recap.as_ref().map(|recap| recap.raid.id.as_str());
        Self {
            settings: SettingsForm::of(read, is_open, known),
            next,
            history: answer
                .history
                .iter()
                .filter(|raid| Some(raid.id.as_str()) != shown_in_full)
                .map(|raid| Past::of(raid, known))
                .collect(),
            live: answer
                .state
                .open
                .as_ref()
                .map(|open| Live::of(open, &answer.state.teams)),
            recap: answer.recap.as_ref().map(|recap| Recap::of(recap, known)),
            bosses: answer
                .bosses
                .iter()
                .map(|boss| Card::of(boss, known))
                .collect(),
            restores: format!("{}/raid/bosses/restore", known.home),
            form: Form::asked(&answer.bosses, &answer.spells, known),
        }
    }
}
