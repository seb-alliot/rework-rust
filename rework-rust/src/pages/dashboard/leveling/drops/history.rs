//! The drops that fell, the latest first, and who claimed one of them.
use chrono::SecondsFormat;
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    kind_form::{SHOWN, kind_name, mode_name},
    saved::{Fallen, Winner},
};
use crate::pages::dashboard::shared::{
    discord_text::{Piece, pieces},
    translated_texts::{date_and_time, number, text, text_with},
};

/// As `components/drops/history.html` takes it.
#[derive(Serialize)]
pub struct History {
    /// The only kind shown; empty for them all.
    kind: String,
    filters: Vec<Filter>,
    rows: Vec<Row>,
    /// Where the older drops are, when there are some.
    more: Option<String>,
    /// Where the latest are, when these are older ones.
    latest: Option<String>,
}

/// As `components/actions/filters.html` takes it.
#[derive(Serialize)]
struct Filter {
    label: String,
    href: String,
    active: bool,
}

#[derive(Serialize)]
struct Row {
    id: String,
    date: String,
    kind: String,
    mode: String,
    amount: String,
    is_jackpot: bool,
    item: Option<FallenItem>,
    claims: String,
    /// What opens its winners, read out; `None` when nobody claimed it.
    winners: Option<String>,
    /// Where they are.
    winners_at: String,
}

#[derive(Serialize)]
struct FallenItem {
    emoji: Vec<Piece>,
    name: String,
}

/// Which drops are shown.
pub struct Place<'a> {
    /// The page.
    pub here: &'a str,
    /// The only kind shown, if any.
    pub kind: Option<&'a str>,
    /// Not from the latest one.
    pub is_older: bool,
}

impl History {
    pub fn of(drops: &[Fallen], has_more: bool, place: &Place, zone: &Tz) -> Self {
        let &Place {
            here,
            kind,
            is_older,
        } = place;
        let address = |kind: Option<&str>| match kind {
            Some(kind) => format!("{here}?history={kind}"),
            None => here.to_owned(),
        };
        let all = Filter {
            label: text("drop_history_filter_all"),
            href: address(None),
            active: kind.is_none(),
        };
        let kinds = SHOWN.iter().map(|&(key, name, ..)| Filter {
            label: text(name),
            href: address(Some(key)),
            active: kind == Some(key),
        });
        let more = drops.last().filter(|_| has_more).map(|last| {
            let before = last.created_at.to_rfc3339_opts(SecondsFormat::Millis, true);
            let kind = kind
                .map(|kind| format!("history={kind}&"))
                .unwrap_or_default();
            format!("{here}?{kind}before={}", urlencoding::encode(&before))
        });
        Self {
            kind: kind.unwrap_or_default().to_owned(),
            latest: is_older.then(|| address(kind)),
            filters: std::iter::once(all).chain(kinds).collect(),
            rows: drops.iter().map(|drop| Row::of(drop, here, zone)).collect(),
            more,
        }
    }
}

impl Row {
    fn of(drop: &Fallen, here: &str, zone: &Tz) -> Self {
        let date = date_and_time(&drop.created_at, zone);
        Self {
            id: drop.id.clone(),
            winners_at: format!("{here}?winners={}", urlencoding::encode(&drop.id)),
            kind: kind_name(&drop.kind),
            mode: mode_name(&drop.mode),
            amount: number(drop.amount),
            is_jackpot: drop.jackpot,
            item: drop.item.as_ref().map(|item| FallenItem {
                emoji: pieces(&item.emoji),
                name: item.name.clone(),
            }),
            claims: if drop.max_claims > 0 {
                format!("{} / {}", drop.claim_count, drop.max_claims)
            } else {
                text_with(
                    "drop_history_unlimited",
                    &[("count", &drop.claim_count.to_string())],
                )
            },
            winners: (drop.claim_count > 0)
                .then(|| text_with("drop_history_winners_toggle", &[("date", &date)])),
            date,
        }
    }
}

/// Who claimed a drop, as `pages/dashboard/leveling/_drops_winners.html` shows
/// them.
#[derive(Serialize)]
pub struct WinnerChip {
    /// The id of a member who left the server.
    name: String,
    is_id: bool,
    avatar: Option<String>,
    /// What to say of a gain that isn't paid.
    unpaid: Option<String>,
}

impl WinnerChip {
    pub fn of(winner: Winner) -> Self {
        Self {
            is_id: winner.name.is_none(),
            name: winner.name.unwrap_or(winner.user_id),
            avatar: winner.avatar_url,
            unpaid: match winner.status.as_str() {
                "pending" => Some(text("drop_winner_pending")),
                "abandoned" => Some(text("drop_winner_abandoned")),
                _ => None,
            },
        }
    }
}
