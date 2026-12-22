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
    filters: Vec<Filter>,
    rows: Vec<Row>,
    /// Where the older drops are, when there are some.
    more: Option<String>,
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
}

#[derive(Serialize)]
struct FallenItem {
    emoji: Vec<Piece>,
    name: String,
}

impl History {
    /// `kind`: the only kind shown, if any. `here`: the page.
    pub fn of(drops: &[Fallen], has_more: bool, kind: Option<&str>, here: &str, zone: &Tz) -> Self {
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
            format!(
                "{here}?{kind}before={}&part=history",
                urlencoding::encode(&before)
            )
        });
        Self {
            filters: std::iter::once(all).chain(kinds).collect(),
            rows: drops.iter().map(|drop| Row::of(drop, zone)).collect(),
            more,
        }
    }
}

impl Row {
    fn of(drop: &Fallen, zone: &Tz) -> Self {
        let date = date_and_time(&drop.created_at, zone);
        Self {
            id: drop.id.clone(),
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

/// Who claimed a drop, as `pages/dashboard/leveling/drops_winners.html` shows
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
