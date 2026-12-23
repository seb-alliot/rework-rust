//! `GET /drops`: the settings of the drops, what each kind gives, how the
//! last week went and the latest drops.
use chrono::TimeDelta;
use runique::prelude::serde_json::{Map, Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::history::{self, DROPS, KINDS};
use crate::{
    common::{
        db::now,
        format::{iso_date, merged},
        response::Failure,
        sent_values::{clamped, number},
    },
    entities::{
        drop, drop_claim,
        drop_config::{self, ActiveModel, Model},
        guild,
    },
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        language,
        network::data_server,
    },
};

/// The days the advice of the page looks back on.
const DAYS_JUDGED: i64 = 7;
pub(super) const ITEM: &str = "RPG_ITEM";
const MOST_ITEMS: usize = 25;
const JACKPOT_CHANCES: [i32; 3] = [10, 20, 50];
const USUAL_JACKPOT_CHANCE: i32 = 20;
const JACKPOT_MULTIPLIERS: [i32; 3] = [3, 5, 10];
const USUAL_JACKPOT_MULTIPLIER: i32 = 5;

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
pub(super) fn usual_row(guild_id: &str, kind: &str) -> ActiveModel {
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
pub(super) async fn of_each_kind(db: &ADb, guild_id: &str) -> Result<Vec<Model>, DbErr> {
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

/// The items a drop picks from: each once, with its weight from 1 to 100.
pub(super) fn items_of(stored: &Value) -> Vec<Value> {
    let mut seen: Vec<&str> = Vec::new();
    let mut items = Vec::new();
    for entry in stored.as_array().into_iter().flatten() {
        let id = entry
            .get("itemId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if id.is_empty() || seen.contains(&id) {
            continue;
        }
        let weight =
            number(entry.get("weight")).map_or(1.0, |weight| weight.trunc().clamp(1.0, 100.0));
        seen.push(id);
        items.push(json!({ "itemId": id, "weight": weight as i64 }));
        if items.len() >= MOST_ITEMS {
            break;
        }
    }
    items
}

/// The amounts of a way of dropping, within what the kind allows and in
/// order.
fn amounts(enabled: bool, least: i32, most: i32, highest: i32) -> Map<String, Value> {
    let least = least.clamp(1, highest);
    let most = most.clamp(1, highest);
    let mut amounts = Map::new();
    amounts.insert("enabled".to_string(), json!(enabled));
    amounts.insert("minAmount".to_string(), json!(Ord::min(least, most)));
    amounts.insert("maxAmount".to_string(), json!(Ord::max(least, most)));
    amounts
}

/// The settings of a kind as the page reads them, brought back within their
/// limits as `normalizeDropTypeSettings` does.
pub(super) fn shown(row: &Model) -> Value {
    let highest = if row.kind == ITEM { 10 } else { 1_000_000 };
    let waits_for_messages = if row.activity_min_messages <= 0 {
        0
    } else {
        row.activity_min_messages.clamp(1, 50)
    };
    let mut race = amounts(
        row.race_enabled,
        row.race_min_amount,
        row.race_max_amount,
        highest,
    );
    let winners = row.race_winner_count.clamp(2, 50);
    race.insert("winnerCount".to_string(), json!(winners));
    let mut window = amounts(
        row.window_enabled,
        row.window_min_amount,
        row.window_max_amount,
        highest,
    );
    let lasts = row.window_duration_minutes.clamp(5, 1440);
    window.insert("durationMinutes".to_string(), json!(lasts));

    json!({
        "type": row.kind,
        "nextDropAt": row.next_drop_at.as_ref().map(iso_date),
        "enabled": row.enabled,
        "items": items_of(&row.items),
        "channelId": row.channel_id,
        "intervalMinutes": row.interval_minutes.clamp(5, 10_080),
        "activity": {
            "minMessages": waits_for_messages,
            "windowMinutes": row.activity_window_minutes.clamp(5, 120),
        },
        "first": amounts(row.first_enabled, row.first_min_amount, row.first_max_amount, highest),
        "race": race,
        "window": window,
    })
}

/// A limit of the rules to pick up a drop: 0, "no limit", under 1.
fn limit(rules: &Value, name: &str, highest: f64) -> i64 {
    number(rules.get(name))
        .filter(|limit| *limit >= 1.0)
        .map_or(0, |limit| limit.trunc().min(highest) as i64)
}

/// How many closed drops of each kind since `since`, those nobody picked up
/// only when `unclaimed`.
async fn closed_by_kind(
    db: &ADb,
    data_id: &str,
    since: NaiveDateTime,
    unclaimed: bool,
) -> Result<Vec<(String, i64)>, DbErr> {
    let mut closed = drop::Entity::find()
        .select_only()
        .column(drop::Column::Kind)
        .column_as(drop::Column::Id.count(), "closed")
        .filter(drop::Column::GuildId.eq(data_id))
        .filter(drop::Column::CreatedAt.gte(since))
        .filter(drop::Column::ClosedAt.is_not_null());
    if unclaimed {
        closed = closed.filter(drop::Column::ClaimCount.eq(0));
    }
    closed
        .group_by(drop::Column::Kind)
        .into_tuple::<(String, i64)>()
        .all(db)
        .await
}

fn count_of(counts: &[(String, i64)], kind: &str) -> i64 {
    counts
        .iter()
        .find(|(counted, _)| counted == kind)
        .map_or(0, |(_, count)| *count)
}

/// The columns of the server's row the drops follow, in the order they are
/// read.
type ServerSettings = (
    bool,
    Option<String>,
    Option<String>,
    bool,
    i32,
    i32,
    bool,
    i32,
    i32,
    Value,
);

/// What the drops of the whole server follow, as its row has it; `None` for a
/// server the database doesn't know.
pub(super) async fn of_server(db: &ADb, guild_id: &str) -> Result<Option<Value>, DbErr> {
    let row: Option<ServerSettings> = guild::Entity::find()
        .select_only()
        .columns([
            guild::Column::DropsEnabled,
            guild::Column::DropChannelId,
            guild::Column::DropMentionRoleId,
            guild::Column::DropMentionJackpotOnly,
            guild::Column::DropLifetimeMinutes,
            guild::Column::DropDeleteAfterMinutes,
            guild::Column::DropJackpotEnabled,
            guild::Column::DropJackpotChance,
            guild::Column::DropJackpotMultiplier,
            guild::Column::DropClaimRules,
        ])
        .filter(guild::Column::Id.eq(guild_id))
        .into_tuple()
        .one(db)
        .await?;
    let settings = row.map(
        |(
            enabled,
            channel,
            mentioned_role,
            mention_jackpot_only,
            lifetime,
            delete_after,
            jackpot_enabled,
            jackpot_chance,
            jackpot_multiplier,
            claim_rules,
        )| {
            json!({
                "dropsEnabled": enabled,
                "dropChannelId": channel,
                "dropMentionRoleId": mentioned_role,
                "dropMentionJackpotOnly": mention_jackpot_only,
                "dropLifetimeMinutes": lifetime,
                "dropDeleteAfterMinutes": delete_after,
                "dropJackpotEnabled": jackpot_enabled,
                "dropJackpotChance": jackpot_chance,
                "dropJackpotMultiplier": jackpot_multiplier,
                "dropClaimRules": claim_rules,
            })
        },
    );
    Ok(settings)
}

/// One of the `choices`, `usual` for anything else.
fn chosen(sent: &Value, choices: [i32; 3], usual: i32) -> i32 {
    let sent = number(Some(sent));
    let known = choices
        .into_iter()
        .find(|choice| sent == Some(f64::from(*choice)));
    known.unwrap_or(usual)
}

/// The same settings brought back within their limits, as
/// `normalizeDropGlobalSettings` does.
pub(super) fn within_limits(settings: &Value) -> Value {
    let rules = &settings["dropClaimRules"];
    let role_needed = rules["requiredRoleId"]
        .as_str()
        .filter(|role| !role.is_empty());
    let deleted_after = number(settings.get("dropDeleteAfterMinutes"))
        .filter(|minutes| *minutes >= 1.0)
        .map_or(0, |minutes| minutes.trunc().min(1440.0) as i32);
    json!({
        "dropsEnabled": settings["dropsEnabled"],
        "dropChannelId": settings["dropChannelId"],
        "dropMentionRoleId": settings["dropMentionRoleId"],
        "dropMentionJackpotOnly": settings["dropMentionJackpotOnly"],
        "dropLifetimeMinutes": clamped(settings.get("dropLifetimeMinutes"), 5..=1440, 60),
        "dropDeleteAfterMinutes": deleted_after,
        "dropJackpotEnabled": settings["dropJackpotEnabled"],
        "dropJackpotChance": chosen(
            &settings["dropJackpotChance"],
            JACKPOT_CHANCES,
            USUAL_JACKPOT_CHANCE,
        ),
        "dropJackpotMultiplier": chosen(
            &settings["dropJackpotMultiplier"],
            JACKPOT_MULTIPLIERS,
            USUAL_JACKPOT_MULTIPLIER,
        ),
        "dropClaimRules": {
            "dailyLimit": limit(rules, "dailyLimit", 100.0),
            "minMemberDays": limit(rules, "minMemberDays", 365.0),
            "requiredRoleId": role_needed,
        },
    })
}

/// `GET /drops`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, DROPS).await?.rights(DROPS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(DROPS));
    }
    let guild_id = member.guild_id.as_str();

    let Some(settings) = of_server(db, guild_id).await? else {
        let why = t("api.server_not_in_database");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };

    let data_id = data_server(db, guild_id).await;
    let since = now() - TimeDelta::days(DAYS_JUDGED);
    let abandoned = drop_claim::Entity::find()
        .filter(drop_claim::Column::GuildId.eq(data_id.as_str()))
        .filter(drop_claim::Column::AbandonedAt.gte(since))
        .count(db);
    let (kinds, closed, unclaimed, lang, abandoned) = tokio::join!(
        of_each_kind(db, guild_id),
        closed_by_kind(db, &data_id, since, false),
        closed_by_kind(db, &data_id, since, true),
        language::chosen(db, guild_id),
        abandoned,
    );
    let (kinds, closed, unclaimed, abandoned) = (kinds?, closed?, unclaimed?, abandoned?);
    let (has_more, latest) = history::page(db, data_id, None, None).await?;

    let kinds: Vec<Value> = kinds.iter().map(shown).collect();
    let outcomes: Map<String, Value> = KINDS
        .into_iter()
        .map(|kind| {
            let counted = json!({
                "closed": count_of(&closed, kind),
                "unclaimed": count_of(&unclaimed, kind),
            });
            (kind.to_string(), counted)
        })
        .collect();
    // The texts of an announcement, with their placeholders left for the preview.
    let resources: Map<String, Value> = KINDS
        .into_iter()
        .map(|kind| {
            let name = format!("bot.drop_resource_{}", kind.to_lowercase());
            (kind.to_string(), json!(lang.get(&name)))
        })
        .collect();
    let rest = json!({
        "configs": kinds,
        "weeklyOutcomes": outcomes,
        "abandonedClaims": abandoned,
        "announcement": {
            "locale": lang.code(),
            "title": lang.get("bot.drop_announce_title"),
            "jackpotTitle": lang.get("bot.drop_jackpot_title"),
            "claimButton": lang.get("bot.drop_claim_button"),
            "first": lang.get("bot.drop_announce_desc_first"),
            "race": lang.get("bot.drop_announce_desc_race"),
            "window": lang.get("bot.drop_announce_desc_window"),
            "resources": resources,
        },
        "recentDrops": latest,
        "recentDropsHasMore": has_more,
    });
    Ok(Json(merged([within_limits(&settings), rest])).into_response())
}
