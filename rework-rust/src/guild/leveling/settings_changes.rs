//! `PATCH /leveling`: how members earn levels. Another curve moves every
//! member at once.
use runique::prelude::serde_json::{Map, Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t};

use super::{
    LEVELING, Right, enter_to_change,
    levels::{realignment::realign, role_catch_up},
    settings::{ShownSettings, usual_settings},
};
use base_database::{
    db::{create_or_change, set_if_present},
    whole_row::{changed_row, whole_row},
};
use base_redis::shared_with_bot::{forget_key, forget_server_at_once};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::number;
use entities_progression::{
    level_config::{Column, Entity, Model},
    member_level,
};
use entities_servers::guild;
use guild_core::{access::Own, hold_server, journal, network::data_server_of};
use guild_progression::levels::Curve;

/// Written as they are sent.
const PLAIN: [&str; 15] = [
    "enabled",
    "xpMin",
    "xpMax",
    "cooldownSeconds",
    "vocalXpPerMin",
    "levelUpChannelId",
    "levelUpMessage",
    "stackRewards",
    "ignoredChannels",
    "ignoredRoles",
    "xpMultipliers",
    "lengthBonusEnabled",
    "voiceRequireUnmuted",
    "voiceRequireUndeafened",
    "voiceIgnoreAfkChannel",
];
/// The only one that may be emptied: the message then goes where the member is.
const EMPTIED: &str = "levelUpChannelId";

const MOST_BARRED: usize = 500;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangedAnswer {
    pub config: ShownSettings,
    /// How many levels the new curve moved; `null` when it couldn't.
    pub resynced: Option<u64>,
    pub role_resync: role_catch_up::CatchUpStatus,
}

pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member, LEVELING, Right::Configure).await?;
    let Value::Object(sent) = sent else {
        return Err(bad_request("api.body_missing"));
    };
    let guild_id = member.guild_id.as_str();
    let changes = changes_in(&sent)?;

    let transaction = db.begin().await?;
    // The server is held meanwhile: of two curves sent at once, each is compared
    // with the one before it.
    hold_server(&transaction, guild_id).await?;
    let before = search!(Entity => GuildId eq guild_id)
        .into_select()
        .one(&transaction)
        .await?
        .unwrap_or_else(|| usual_settings(guild_id));
    let row = changed_row(&before, &changes).map_err(|_| bad_request("api.payload_invalid"))?;
    let saved = create_or_change(&transaction, row, &[Column::GuildId]).await?;
    let barred = |name: &str| set_if_present(barred_ids(sent.get(name)).map(Some));
    let barred = guild::ActiveModel {
        progression_blacklist_user_ids: barred("progressionBlacklistUserIds"),
        progression_blacklist_role_ids: barred("progressionBlacklistRoleIds"),
        progression_blacklist_channel_ids: barred("progressionBlacklistChannelIds"),
        ..Default::default()
    };
    if barred.is_changed() {
        guild_core::save(&transaction, guild_id, barred).await?;
    }
    let config = ShownSettings::of(&transaction, guild_id, whole_row(&saved)).await?;
    transaction.commit().await?;

    let resynced = if has_same_curve(&before, &saved) {
        Some(0)
    } else {
        follow_curve(db, guild_id, &saved).await
    };
    for kept in ["level_config", "config"] {
        forget_key(&engine, &format!("guild:{guild_id}:{kept}")).await;
    }
    forget_server_at_once(&engine, guild_id).await;
    let details = format!("Configuration modifiée. Actif: {}", saved.enabled);
    journal::note_by_hand(db, &member, "Leveling", "Mise à jour Leveling", &details).await;
    Ok(Json(ChangedAnswer {
        config,
        resynced,
        role_resync: role_catch_up::status(guild_id),
    })
    .into_response())
}

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// The settings to write, brought back within their limits. What isn't sent
/// stays as it is.
fn changes_in(sent: &Map<String, Value>) -> Result<Map<String, Value>, Failure> {
    let mut changes = Map::new();
    for name in PLAIN {
        if let Some(value) = sent.get(name) {
            if value.is_null() && name != EMPTIED {
                return Err(bad_request("api.payload_invalid"));
            }
            changes.insert(name.to_string(), value.clone());
        }
    }
    let number_of = |name: &str| {
        let value = sent.get(name);
        let number = number(value);
        if value.is_some() && number.is_none() {
            return Err(bad_request("api.payload_invalid"));
        }
        Ok(number)
    };
    // A field the dashboard emptied comes as `null`: it leaves the setting as it is
    // instead of writing the lowest value.
    let filled = |name: &str| match sent.get(name) {
        Some(Value::Null) => Ok(None),
        _ => number_of(name),
    };

    if let Some(threshold) = number_of("lengthBonusThreshold")? {
        let threshold = threshold.floor().max(1.0) as i64;
        changes.insert("lengthBonusThreshold".into(), json!(threshold));
    }
    if let Some(multiplier) = number_of("lengthBonusMaxMultiplier")? {
        let multiplier = multiplier.clamp(1.0, 10.0);
        changes.insert("lengthBonusMaxMultiplier".into(), json!(multiplier));
    }
    let base_xp = filled("curveBaseXp")?;
    let linear_xp = filled("curveLinearXp")?;
    let exponent = filled("curveExponent")?;
    let max_level = filled("maxLevel")?;
    let curve = Curve::normalised(base_xp, linear_xp, exponent, max_level);
    for (name, is_sent, value) in [
        (
            "curveBaseXp",
            base_xp.is_some(),
            json!(curve.base_xp as i64),
        ),
        (
            "curveLinearXp",
            linear_xp.is_some(),
            json!(curve.linear_xp as i64),
        ),
        ("curveExponent", exponent.is_some(), json!(curve.exponent)),
        ("maxLevel", max_level.is_some(), json!(curve.max_level)),
    ] {
        if is_sent {
            changes.insert(name.into(), value);
        }
    }
    for (name, lowest, highest) in [
        ("voiceMinMembers", 1.0, 25.0),
        ("dailyXpCap", 0.0, 1_000_000.0),
    ] {
        if let Some(number) = filled(name)? {
            let number = number.floor().clamp(lowest, highest) as i64;
            changes.insert(name.into(), json!(number));
        }
    }
    Ok(changes)
}

/// The members, roles or channels that never earn anything: only identifiers go
/// through, each gain of experience reads them. `None` when no list is sent.
fn barred_ids(sent: Option<&Value>) -> Option<Vec<String>> {
    let is_id =
        |id: &str| (15..=25).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    let mut ids: Vec<String> = Vec::new();
    for id in sent?.as_array()?.iter().filter_map(Value::as_str) {
        if ids.len() == MOST_BARRED {
            break;
        }
        if is_id(id) && !ids.iter().any(|kept| kept == id) {
            ids.push(id.to_string());
        }
    }
    Some(ids)
}

fn has_same_curve(before: &Model, after: &Model) -> bool {
    before.curve_base_xp == after.curve_base_xp
        && before.curve_linear_xp == after.curve_linear_xp
        && before.curve_exponent == after.curve_exponent
        && before.max_level == after.max_level
}

/// Moves the members to the levels of the curve just saved. The settings are
/// written: a failure is told in the answer without refusing them.
async fn follow_curve(db: &ADb, guild_id: &str, saved: &Model) -> Option<u64> {
    let curve = Curve::normalised(
        Some(f64::from(saved.curve_base_xp)),
        Some(f64::from(saved.curve_linear_xp)),
        Some(saved.curve_exponent),
        Some(f64::from(saved.max_level)),
    );
    let data_id = data_server_of(db, guild_id, member_level::Entity).await;
    match realign(db, guild_id, &data_id, &curve, saved.stack_rewards).await {
        Ok(count) => {
            tracing::info!(guild_id, count, "courbe modifiée, niveaux réalignés");
            Some(count)
        }
        Err(error) => {
            tracing::error!(%error, guild_id, "réalignement des niveaux impossible");
            None
        }
    }
}
