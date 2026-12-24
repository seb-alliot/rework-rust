//! The clans of a server and its RPG, on three pages: the war of the clans
//! (`war.rs`), the raid and the quests (`rpg.rs`), and both at once
//! (`board.rs`). The parts they share are written here, by theme.
mod adventures;
mod answer;
mod bets;
pub mod board;
mod debts;
pub mod rpg;
mod scores;
mod season;
pub mod war;

use runique::prelude::*;

use self::answer::Person;
use super::safe_color;
use base::common::writing::format::without_accents;
use pages_core::dashboard::shared::{
    figures::measures::PageTab,
    page::page_links::query_of,
    writing::translated_texts::{Texts, decimal, text, text_with},
};

/// The color of a clan whose role has none.
const USUAL_COLOR: &str = "#94a3b8";
/// Fewer letters look for nothing.
const LETTERS_TO_SEARCH: usize = 2;
const DECIMALS: usize = 3;

/// What the addresses of these pages say after the `?`.
#[derive(Deserialize)]
pub struct Asked {
    #[serde(default)]
    q: String,
    #[serde(default)]
    tab: String,
    #[serde(default)]
    mode: String,
}

impl Asked {
    fn words(&self) -> Option<&str> {
        let words = self.q.trim();
        (words.chars().count() >= LETTERS_TO_SEARCH).then_some(words)
    }
}

/// What the lists shared by `/clan` and `/clan-rpg` say.
const LIST_TEXTS: &[&str] = &[
    "clan_public_bets_desc",
    "clan_public_bets_title",
    "clan_public_bettors_col_net",
    "clan_public_bettors_col_record",
    "clan_public_bettors_col_reward",
    "clan_public_bettors_col_streak",
    "clan_public_bettors_desc",
    "clan_public_bettors_title",
    "clan_public_bettors_top1",
    "clan_public_clan_badge",
    "clan_public_col_date",
    "clan_public_col_score",
    "clan_public_col_source",
    "clan_public_col_user",
    "clan_public_credit_badge_hint",
    "clan_public_credit_share_desc",
    "clan_public_debt_average_hint",
    "clan_public_debt_average_label",
    "clan_public_debt_clan_clear",
    "clan_public_debt_clan_total",
    "clan_public_debt_engaged_desc",
    "clan_public_debt_people_label",
    "clan_public_debt_search_scope",
    "clan_public_debt_total_label",
    "clan_public_debt_unaffiliated_desc",
    "clan_public_debt_unaffiliated_title",
    "clan_public_no_members_found",
    "clan_public_no_points_yet",
    "clan_public_no_recent_scores",
    "clan_public_recent_scores_desc",
    "clan_public_recent_scores_title",
    "clan_public_search_placeholder",
    "clan_public_season_xp_label",
];

/// The units of the clocks, under the names `js/shared/server_page.js` reads:
/// two of them in one text.
fn clock_texts() -> Texts {
    [
        ("daysHours", "rpg_public_countdown_days"),
        ("hoursMinutes", "rpg_public_countdown_hours"),
        ("minutesSeconds", "rpg_public_countdown_minutes"),
    ]
    .into_iter()
    .map(|(unit, name)| (unit, text(name)))
    .collect()
}

fn amount(value: f64) -> String {
    decimal(value, DECIMALS)
}

/// `+12` or `-3`.
fn signed(value: f64) -> String {
    let sign = if value > 0.0 { "+" } else { "" };
    format!("{sign}{}", amount(value))
}

fn color_or_usual(color: Option<&str>) -> String {
    color
        .and_then(safe_color)
        .unwrap_or(USUAL_COLOR)
        .to_string()
}

/// Whether `person` is looked for, by their name whatever its accents or by
/// their id.
fn matches(person: &Person, words: &str) -> bool {
    without_accents(&person.display_name).contains(&without_accents(words))
        || person
            .user_id
            .as_deref()
            .is_some_and(|id| id.contains(words))
}

/// `il y a 5 minute(s)`, up to the years.
fn ago(date: &DateTime<Utc>) -> String {
    let past = Utc::now() - date;
    let days = past.num_days();
    let (name, count) = if past.num_minutes() < 1 {
        return text("clan_public_just_now");
    } else if past.num_hours() < 1 {
        ("clan_public_minutes_ago", past.num_minutes())
    } else if days < 1 {
        ("clan_public_hours_ago", past.num_hours())
    } else if days < 30 {
        ("clan_public_days_ago", days)
    } else if days < 365 {
        ("clan_public_months_ago", days / 30)
    } else {
        ("clan_public_years_ago", days / 365)
    };
    text_with(name, &[("n", &count.to_string())])
}

/// How far `current` is towards `whole`, out of 100.
fn percent(current: f64, whole: f64) -> f64 {
    if whole <= 0.0 {
        0.0
    } else {
        (current / whole * 100.0).clamp(0.0, 100.0)
    }
}

/// The tabs `open`, each `(its name in the address, its text)`; the search goes
/// from one to the other.
fn tabs(open: &[(&'static str, &str)], active: &str, asked: &Asked) -> Vec<PageTab> {
    open.iter()
        .map(|(tab, name)| PageTab {
            label: text(name),
            icon: "",
            href: query_of(&[("tab", tab), ("q", asked.q.trim())]),
            active: *tab == active,
        })
        .collect()
}
