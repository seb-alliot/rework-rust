//! How the clans climb, and what they win.
use runique::prelude::*;

use super::saved::ClanTower;
use crate::{Known, figures::Figure, tower::rules::Way};
use dashboard_frame::visit::server_choices;
use tools::{
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    writing::translated_texts::{text, text_with},
};

const DAYS: i64 = 7;

/// In hours: the bot takes whole days.
const DURATIONS: [i64; 4] = [24, 48, 72, 96];

pub(super) const MOST_AWARDS: usize = 5;

/// The bot's own limits (`rpgClanTowerPolicy.ts`).
const HOUR: (i64, i64) = (0, 23);

const PER_FLOOR: (i64, i64) = (0, 1000);

const PODIUM: (i64, i64) = (0, 100_000);

const MILESTONE: (i64, i64) = (1, 10_000);

#[derive(Serialize)]
pub struct ClanRules {
    is_missing_clans: bool,
    pub(super) name: String,
    channels: Vec<Choice>,
    channel: String,
    days: Vec<SelectOption>,
    hour: [Figure; 1],
    durations: Vec<SelectOption>,
    afters: [Way; 2],
    is_fogged: bool,
}

#[derive(Serialize)]
pub struct ClanRewards {
    is_missing_clans: bool,
    per_floor: [Figure; 1],
    podium: Vec<Figure>,
    pub(super) milestones: Vec<Figure>,
}

impl ClanRules {
    pub async fn of(clan: &ClanTower, known: &Known<'_>) -> Self {
        let settings = &clan.settings;
        let channels = server_choices::writable_channels(known.visit).await;
        let channel = &settings.announce_channel_id;
        Self {
            is_missing_clans: !clan.clans_enabled,
            name: settings.name.clone(),
            channels: with_missing_choices(channels.unwrap_or_default(), &[channel], "#"),
            channel: channel.clone().unwrap_or_default(),
            days: (0..DAYS)
                .map(|day| {
                    SelectOption::of(
                        &day.to_string(),
                        &format!("eco_clan_tower_day_{day}"),
                        day == settings.weekday,
                    )
                })
                .collect(),
            hour: [
                Figure::of("clan.hour", "eco_clan_tower_hour", settings.hour, HOUR)
                    .hinted("eco_clan_tower_attempts_hint"),
            ],
            durations: durations(settings.duration_hours),
            afters: Way::afters(&settings.floors_after),
            is_fogged: settings.generated_fog,
        }
    }
}

/// `picked`: the one of the settings, offered even when it isn't whole days.
fn durations(picked: i64) -> Vec<SelectOption> {
    let mut hours = DURATIONS.to_vec();
    if !hours.contains(&picked) {
        hours.push(picked);
        hours.sort_unstable();
    }
    hours
        .into_iter()
        .map(|hours| SelectOption {
            value: hours.to_string(),
            label: format!("{hours} h"),
            picked: hours == picked,
        })
        .collect()
}

impl ClanRewards {
    pub fn of(clan: &ClanTower) -> Self {
        let settings = &clan.settings;
        let ranked = |rank: usize| rank.to_string();
        Self {
            is_missing_clans: !clan.clans_enabled,
            per_floor: [Figure::of(
                "clan.pointsPerFloor",
                "eco_clan_tower_per_floor",
                settings.points_per_floor,
                PER_FLOOR,
            )
            .hinted("eco_clan_tower_per_floor_hint")],
            podium: (1..)
                .zip(&settings.podium_points)
                .map(|(rank, points)| {
                    let label = text_with("eco_clan_tower_podium", &[("rank", &ranked(rank))]);
                    Figure::labelled("clan.podiumPoints", label, *points, PODIUM)
                })
                .collect(),
            milestones: (1..)
                .zip(&settings.milestones)
                .map(|(rank, floors)| {
                    let bonus = text(&format!("eco_clan_tower_milestone_bonus_{rank}"));
                    let label = text_with(
                        "eco_clan_tower_milestone",
                        &[("rank", &ranked(rank)), ("bonus", &bonus)],
                    );
                    Figure::labelled("clan.milestones", label, *floors, MILESTONE)
                })
                .collect(),
        }
    }
}
