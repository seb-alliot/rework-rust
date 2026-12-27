//! What each kind of drop gives.
use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use crate::history::KINDS;
use base_database::db::now;
use base_writing::{format::iso_date, sent_values::number};
use entities_games::drop_config::{self, ActiveModel, Model};

pub(crate) const ITEM: &str = "RPG_ITEM";

const MOST_ITEMS: usize = 25;

pub(super) const JACKPOT_CHANCES: [i32; 3] = [10, 20, 50];

pub(super) const USUAL_JACKPOT_CHANCE: i32 = 20;

pub(super) const JACKPOT_MULTIPLIERS: [i32; 3] = [3, 5, 10];

pub(super) const USUAL_JACKPOT_MULTIPLIER: i32 = 5;

/// What a kind of drop gives when the server set nothing: the least and the
/// most of a drop for the first to click.
fn usual_amounts(kind: &str) -> (i32, i32) {
    match kind {
        "RPG_XP" => (25, 150),
        "CLAN_POINTS" => (10, 60),
        "COINS" => (50, 300),
        ITEM => (1, 1),
        _ => (50, 250),
    }
}

/// `amount / by`, rounded as JavaScript rounds, and 1 at least.
fn share(amount: i32, by: i32) -> i32 {
    Ord::max(1, (amount * 2 + by) / (by * 2))
}

/// The row of a kind the server never set, as the bot writes it.
pub(crate) fn usual_row(guild_id: &str, kind: &str) -> ActiveModel {
    let (least, most) = usual_amounts(kind);
    ActiveModel {
        guild_id: Set(guild_id.to_string()),
        kind: Set(kind.to_string()),
        enabled: Set(false),
        items: Set(json!([])),
        channel_id: Set(None),
        interval_minutes: Set(360),
        activity_min_messages: Set(0),
        activity_window_minutes: Set(15),
        first_enabled: Set(true),
        first_min_amount: Set(least),
        first_max_amount: Set(most),
        race_enabled: Set(false),
        race_winner_count: Set(3),
        race_min_amount: Set(share(least, 2)),
        race_max_amount: Set(share(most, 2)),
        window_enabled: Set(false),
        window_duration_minutes: Set(10),
        window_min_amount: Set(share(least, 4)),
        window_max_amount: Set(share(most, 4)),
        ..Default::default()
    }
}

/// The settings of each kind, written the first time they are read. They are
/// the server's own, even inside a network. Two requests may write them at
/// once: the second one leaves the rows of the first.
pub(crate) async fn of_each_kind(db: &ADb, guild_id: &str) -> Result<Vec<Model>, DbErr> {
    let of_server =
        || drop_config::Entity::find().filter(drop_config::Column::GuildId.eq(guild_id));
    let known = of_server().all(db).await?;
    let missing: Vec<&str> = KINDS
        .into_iter()
        .filter(|kind| !known.iter().any(|row| row.kind == *kind))
        .collect();
    if missing.is_empty() {
        return Ok(known);
    }
    // A bulk insert skips `before_save`: the identifier and the date of the
    // last change are set here.
    let rows = missing.into_iter().map(|kind| ActiveModel {
        id: Set(Uuid::now_v7().to_string()),
        updated_at: Set(now()),
        ..usual_row(guild_id, kind)
    });
    drop_config::Entity::insert_many(rows)
        .on_conflict_do_nothing_on([drop_config::Column::GuildId, drop_config::Column::Kind])
        .exec_without_returning(db)
        .await?;
    of_server().all(db).await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeighedItem<'a> {
    pub item_id: &'a str,
    pub weight: i64,
}

/// The items a drop picks from: each once, with its weight from 1 to 100.
pub(crate) fn items_of(stored: &Value) -> Vec<WeighedItem<'_>> {
    let mut items: Vec<WeighedItem<'_>> = Vec::new();
    for entry in stored.as_array().into_iter().flatten() {
        let item_id = entry
            .get("itemId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if item_id.is_empty() || items.iter().any(|known| known.item_id == item_id) {
            continue;
        }
        let weight =
            number(entry.get("weight")).map_or(1.0, |weight| weight.trunc().clamp(1.0, 100.0));
        items.push(WeighedItem {
            item_id,
            weight: weight as i64,
        });
        if items.len() >= MOST_ITEMS {
            break;
        }
    }
    items
}

/// The amounts of a way of dropping.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Amounts {
    pub enabled: bool,
    pub min_amount: i32,
    pub max_amount: i32,
}

impl Amounts {
    /// Within what the kind allows, and in order.
    pub(super) fn within(enabled: bool, least: i32, most: i32, highest: i32) -> Self {
        let least = least.clamp(1, highest);
        let most = most.clamp(1, highest);
        Self {
            enabled,
            min_amount: Ord::min(least, most),
            max_amount: Ord::max(least, most),
        }
    }
}

/// The most of a drop: items fall a few at a time.
pub(crate) fn highest_amount(kind: &str) -> i32 {
    if kind == ITEM { 10 } else { 1_000_000 }
}

/// The settings of a kind as the page reads them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownKind<'a> {
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub next_drop_at: Option<String>,
    pub enabled: bool,
    pub items: Vec<WeighedItem<'a>>,
    pub channel_id: Option<&'a str>,
    pub interval_minutes: i32,
    pub activity: Activity,
    pub first: Amounts,
    pub race: Race,
    pub window: Window,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub min_messages: i32,
    pub window_minutes: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Race {
    #[serde(flatten)]
    pub amounts: Amounts,
    pub winner_count: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Window {
    #[serde(flatten)]
    pub amounts: Amounts,
    pub duration_minutes: i32,
}

/// The settings of a kind brought back within their limits, as
/// `normalizeDropTypeSettings` does.
pub(crate) fn shown_kind(row: &Model) -> ShownKind<'_> {
    let highest = highest_amount(&row.kind);
    ShownKind {
        kind: &row.kind,
        next_drop_at: row.next_drop_at.as_ref().map(iso_date),
        enabled: row.enabled,
        items: items_of(&row.items),
        channel_id: row.channel_id.as_deref(),
        interval_minutes: row.interval_minutes.clamp(5, 10_080),
        activity: Activity {
            min_messages: row.activity_min_messages.clamp(0, 50),
            window_minutes: row.activity_window_minutes.clamp(5, 120),
        },
        first: Amounts::within(
            row.first_enabled,
            row.first_min_amount,
            row.first_max_amount,
            highest,
        ),
        race: Race {
            amounts: Amounts::within(
                row.race_enabled,
                row.race_min_amount,
                row.race_max_amount,
                highest,
            ),
            winner_count: row.race_winner_count.clamp(2, 50),
        },
        window: Window {
            amounts: Amounts::within(
                row.window_enabled,
                row.window_min_amount,
                row.window_max_amount,
                highest,
            ),
            duration_minutes: row.window_duration_minutes.clamp(5, 1440),
        },
    }
}
