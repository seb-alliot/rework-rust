//! What the players, or their teams, reach within a time to be rewarded. The quests
//! of `/quests` are the same ones, with their conditions: they are kept as they are.
mod form;

use runique::prelude::*;

use super::Known;
use dashboard_frame::visit::member_visit::Visit;
use form::{Form, mode_name};
use guild_economy::rewards::quests;
use page_quests::objectives;
use tools::{
    answers::route_answers::read_answer,
    discord::discord_text::{Piece, pieces},
    writing::translated_texts::{day_and_time, number, text, text_with},
};

const TEAM: &str = "TEAM";

const CLAN: &str = "CLAN";

pub const GUILD: &str = "RPG_GUILD";

/// `/economy/quests`, as the bot answers it.
#[derive(Deserialize)]
pub struct Read {
    quests: Vec<Quest>,
    objectives: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Quest {
    id: String,
    name: String,
    description: String,
    emoji: String,
    objective: String,
    target: i64,
    scope: String,
    team_mode: String,
    repeatable: bool,
    window_hours: i64,
    reward_coins: i64,
    reward_xp: i64,
    reward_clan_points: i64,
    enabled: bool,
    window_ends_at: Option<DateTime<Utc>>,
}

#[derive(Serialize)]
pub struct QuestsTab<'a> {
    are_clans_off: bool,
    quests: Vec<Card<'a>>,
    form: Option<Form<'a>>,
}

#[derive(Serialize)]
struct Card<'a> {
    emoji: Vec<Piece>,
    name: &'a str,
    description: &'a str,
    badges: Vec<Badge>,
    goal: String,
    xp: Option<String>,
    coins: Option<String>,
    points: Option<Points>,
    ends: Option<String>,
    is_on: bool,
    edit: String,
    delete: String,
    question: String,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
}

#[derive(Serialize)]
struct Points {
    label: String,
    /// The module that takes them is off.
    is_dormant: bool,
}

impl Read {
    pub async fn of(visit: &Visit) -> Option<Self> {
        read_answer(quests::read(visit.engine(), visit.member.clone())).await
    }
}

impl<'a> QuestsTab<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        let edited = known
            .asked
            .edit
            .as_deref()
            .and_then(|id| read.quests.iter().find(|quest| quest.id == id));
        let is_written = known.may_manage && (edited.is_some() || known.asked.new.is_some());
        Self {
            are_clans_off: !known.config.clans_enabled,
            form: is_written.then(|| Form::of(edited, &read.objectives, known)),
            quests: read
                .quests
                .iter()
                .map(|quest| Card::of(quest, known))
                .collect(),
        }
    }
}

impl Quest {
    fn is_team(&self) -> bool {
        self.scope == TEAM
    }

    fn is_by_guilds(&self) -> bool {
        self.is_team() && self.team_mode == GUILD
    }
}

impl<'a> Card<'a> {
    fn of(quest: &'a Quest, known: &Known) -> Self {
        let badge = |name, tone| Badge {
            label: text(name),
            tone,
        };
        let mut badges = Vec::new();
        if quest.is_team() {
            badges.push(badge("eco_quest_scope_team", "primary"));
            badges.push(badge(mode_name(&quest.team_mode), "neutral"));
        } else {
            badges.push(badge("eco_quest_scope_member", "neutral"));
        }
        if quest.repeatable {
            badges.push(badge("eco_quest_badge_repeatable", "success"));
        }
        if !quest.enabled {
            badges.push(badge("eco_bestiary_badge_disabled", "danger"));
        }
        let given = |value: i64| (value > 0).then(|| format!("+{}", number(value)));
        let is_by_guilds = quest.is_by_guilds();
        Self {
            emoji: pieces(&quest.emoji),
            name: &quest.name,
            description: &quest.description,
            badges,
            goal: text_with(
                "eco_quest_goal",
                &[
                    ("target", &number(quest.target)),
                    ("objective", &objectives::name_of(&quest.objective)),
                    ("hours", &quest.window_hours.to_string()),
                ],
            ),
            xp: given(quest.reward_xp).map(|xp| format!("{} {xp}", text("eco_xp"))),
            coins: given(quest.reward_coins),
            points: (quest.reward_clan_points > 0).then(|| Points {
                label: points_label(quest.reward_clan_points, is_by_guilds),
                is_dormant: !known.config.has_teams(is_by_guilds),
            }),
            ends: quest.window_ends_at.as_ref().map(|date| {
                text_with(
                    "eco_quest_window_ends",
                    &[("date", &day_and_time(date, &known.zone))],
                )
            }),
            is_on: quest.enabled,
            edit: format!("{}?edit={}", known.address, quest.id),
            delete: format!("{}/quests/{}/delete", known.home, quest.id),
            question: text_with("eco_quest_delete_confirm", &[("name", &quest.name)]),
        }
    }
}

/// What the teams earn: points of their clan, or the XP of their guild.
pub fn points_label(points: i64, is_by_guilds: bool) -> String {
    let name = if is_by_guilds {
        "eco_quest_guild_xp_short"
    } else {
        "eco_bestiary_clan_points_short"
    };
    text_with(name, &[("points", &number(points))])
}
