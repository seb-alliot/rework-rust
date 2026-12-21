//! The form of a season, new or saved. The bot checks what it is sent.
use chrono::TimeDelta;
use runique::prelude::*;

use super::{
    Reader,
    announcements::{self, Announcement},
    answer::{Season, Status},
    prizes::Prize,
};
use crate::pages::dashboard::shared::{
    assignable_roles::Refusal,
    form_choices::{Choice, keeping},
    translated_texts::{text, text_with},
};

/// The bot's own limits.
const LONGEST_NAME: u32 = 80;
const MOST_REWARDS: u32 = 10;
const MOST_TIERS: u32 = 5;
const LOWEST_RANK: i64 = 100;
const HIGHEST_TIER: i64 = 10_000_000;
const MOST_COINS: i64 = 1_000_000;

const USUAL_LENGTH: TimeDelta = TimeDelta::days(30);

#[derive(Serialize)]
pub struct Form {
    title: String,
    description: String,
    save: String,
    /// `POST /api/…` for a new season, `PATCH /api/…/{id}` for another.
    writes: String,
    /// Where it leads once saved, or left.
    after: String,
    name: String,
    longest_name: u32,
    start: DateTime<Utc>,
    /// The XP of each member was read that day: it doesn't change any more.
    keeps_start: bool,
    start_hint: String,
    end: DateTime<Utc>,
    /// Its first day has come but another season is running.
    waits: Option<String>,
    channels: Vec<Choice>,
    channel_id: String,
    renews: bool,
    reminds: bool,
    roles: Vec<Choice>,
    /// Why some of them can't be given.
    refusals: Vec<String>,
    top_role_id: String,
    rewards: Rows,
    tiers: Rows,
    economy_is_off: bool,
    announcements: Vec<Announcement>,
}

/// The rewards for a rank, or for an amount of XP.
#[derive(Serialize)]
struct Rows {
    rows: Vec<Row>,
    most_rows: u32,
    highest: i64,
    most_coins: i64,
}

/// As `components/seasons/prize_fields.html` takes it.
#[derive(Serialize)]
struct Row {
    /// The rank, or the XP.
    from: i64,
    role_id: String,
    coins: i64,
    is_taken_back: bool,
}

impl Form {
    pub fn of(edited: Option<&Season>, reader: &Reader) -> Self {
        let now = Utc::now();
        // A season can't open before the one under way ends.
        let earliest = reader.answer.active_season.as_ref().map_or(now, |active| {
            now.max(active.end_date + TimeDelta::seconds(1))
        });
        let start = edited.map_or(earliest, |season| season.start_date);
        let keeps_start = edited.is_some_and(|season| season.status == Status::Active);
        let channel_id = edited.and_then(|season| season.announce_channel_id.clone());
        let roles = reader
            .roles
            .choices(&edited.map(Season::role_ids).unwrap_or_default());
        let running = reader.answer.active_season.as_ref();
        Self {
            title: text(if edited.is_some() {
                "sea_edit_title"
            } else {
                "sea_create_title"
            }),
            description: edited.map_or_else(
                || text("sea_create_subtitle"),
                |season| format!("#{}", season.number),
            ),
            save: text(if edited.is_some() {
                "sea_btn_save"
            } else {
                "sea_btn_create"
            }),
            writes: edited.map_or_else(
                || format!("POST {}", reader.api),
                |season| format!("PATCH {}/{}", reader.api, season.id),
            ),
            after: if keeps_start {
                reader.address.to_owned()
            } else {
                reader.all_address()
            },
            name: edited.map(|season| season.name.clone()).unwrap_or_default(),
            longest_name: LONGEST_NAME,
            start,
            keeps_start,
            start_hint: text(if keeps_start {
                "sea_start_locked_hint"
            } else {
                "sea_start_hint"
            }),
            end: edited.map_or(start + USUAL_LENGTH, |season| season.end_date),
            waits: running
                .filter(|_| !keeps_start && start <= now)
                .map(|running| text_with("sea_editor_queued", &[("name", &running.name)])),
            channels: keeping(reader.channels.clone(), &[&channel_id], ""),
            channel_id: channel_id.unwrap_or_default(),
            renews: edited.is_some_and(|season| season.auto_renew),
            reminds: edited.is_some_and(|season| season.remind_before_end),
            refusals: reader
                .roles
                .refusals(&roles)
                .into_iter()
                .map(Refusal::reason)
                .collect(),
            roles,
            top_role_id: edited
                .and_then(|season| season.top_role_id.clone())
                .unwrap_or_default(),
            rewards: Rows {
                rows: rows_of(edited.map(Season::rewards), |target| target.rank),
                most_rows: MOST_REWARDS,
                highest: LOWEST_RANK,
                most_coins: MOST_COINS,
            },
            tiers: Rows {
                rows: rows_of(edited.map(Season::tiers), |target| target.min_xp),
                most_rows: MOST_TIERS,
                highest: HIGHEST_TIER,
                most_coins: MOST_COINS,
            },
            economy_is_off: !reader.economy_is_on,
            announcements: edited
                .map(|season| announcements::of(season, reader))
                .unwrap_or_default(),
        }
    }
}

fn rows_of<For>(prizes: Option<&[Prize<For>]>, from: fn(&For) -> i64) -> Vec<Row> {
    prizes
        .unwrap_or_default()
        .iter()
        .map(|prize| Row {
            from: from(&prize.target),
            role_id: prize.role_id.clone().unwrap_or_default(),
            coins: prize.coins,
            is_taken_back: prize.rotate,
        })
        .collect()
}
