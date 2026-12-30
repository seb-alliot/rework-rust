//! Saves the tables giving the sanction of each repetition: those sent take the
//! place of the ones the server had.
use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::{IntoActiveModel, TransactionTrait};
use runique::{
    prelude::*,
    translation::{t, tf},
};

use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{
    request::JsonBody,
    response::{Failure, refused_by_rule},
};
use base_writing::sent_values::{number, text};
use entities_sanctions::{
    sanction_table,
    sanction_tier::{self, SanctionType as Action},
};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
    network::data_server_of,
};

/// The module, and its section.
const SANCTIONS: &str = "sanctions";

/// How serious the warn of a tier is: 0 is a reminder.
const LARGEST_WEIGHT: f64 = 3.0;

/// PostgreSQL takes 65,535 values in a query.
const TIERS_AT_ONCE: usize = 1000;

struct Table {
    /// None for a new one.
    id: Option<String>,
    name: String,
    tiers: Vec<Tier>,
}

struct Tier {
    level: i32,
    action: Action,
    duration_seconds: Option<i32>,
    weight: i32,
    custom_reason: Option<String>,
}

fn refused(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

fn table_in(sent: &Value) -> Result<Table, Failure> {
    let name = text(sent.get("name"));
    if name.is_empty() {
        return Err(refused(&t("api.sanction_table_name_missing")));
    }
    let tiers = sent["tiers"]
        .as_array()
        .ok_or_else(|| refused(&t("api.payload_invalid")))?;
    let mut tiers = tiers
        .iter()
        .map(|tier| tier_in(tier, name))
        .collect::<Result<Vec<_>, _>>()?;
    tiers.sort_by_key(|tier| tier.level);
    if !(1..).zip(&tiers).all(|(level, tier)| level == tier.level) {
        return Err(refused(&tf("api.sanction_table_levels_wrong", &[name])));
    }
    let id = sent["id"].as_str().filter(|id| !id.is_empty());
    Ok(Table {
        id: id.map(str::to_string),
        name: name.to_string(),
        tiers,
    })
}

fn tier_in(sent: &Value, table: &str) -> Result<Tier, Failure> {
    let level = number(sent.get("level")).unwrap_or_default();
    let named = text(sent.get("action"));
    // A table has no tier that puts in jail.
    let action = named
        .parse::<Action>()
        .ok()
        .filter(|action| !matches!(action, Action::Jail))
        .ok_or_else(|| refused(&tf("api.sanction_table_action_wrong", &[named, table])))?;
    let duration_seconds = if matches!(action, Action::Timeout | Action::TempBan) {
        let seconds = number(sent.get("durationSeconds")).filter(|seconds| *seconds > 0.0);
        let seconds = seconds.ok_or_else(|| {
            let level = level.to_string();
            let said = [level.as_str(), named, table];
            refused(&tf("api.sanction_table_duration_missing", &said))
        })?;
        Some(seconds as i32)
    } else {
        None
    };
    let weight = sent["weight"].as_f64().unwrap_or(1.0);
    let reason = text(sent.get("customReason"));
    Ok(Tier {
        level: level as i32,
        weight: if matches!(action, Action::Warn) {
            weight.floor().clamp(0.0, LARGEST_WEIGHT) as i32
        } else {
            1
        },
        action,
        duration_seconds,
        custom_reason: (!reason.is_empty()).then(|| reason.to_string()),
    })
}

/// `PUT /sanctions/tables`
pub async fn send(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let sections = Sections::of(&engine.db, &member, SANCTIONS).await?;
    if !member.access.can_manage_settings() && !sections.rights(SANCTIONS).can_configure {
        return Err(sections::admins_only());
    }
    replace(&engine, &member, &sent).await?;
    Ok(Json(json!({ "ok": true })).into_response())
}

/// Keeps `sent`, the whole list of tables: one left out is deleted. Whoever calls
/// it may change the settings of the server.
pub async fn replace(engine: &AEngine, member: &InGuild, sent: &Value) -> Result<(), Failure> {
    let tables = sent
        .as_array()
        .ok_or_else(|| refused(&t("api.payload_invalid")))?;
    let tables = tables.iter().map(table_in).collect::<Result<Vec<_>, _>>()?;
    let db = &engine.db;
    let data_id = data_server_of(db, &member.guild_id, sanction_table::Entity).await;
    let transaction = db.begin().await?;
    save_tables(&transaction, &data_id, tables)
        .await
        .map_err(refused_by_rule)?;
    transaction.commit().await?;

    let entry = journal::Entry {
        module: "Sanctions",
        action: "Mise à jour tableaux de sanction",
        details: "Les tableaux de sanction ont été reconfigurés.",
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

async fn save_tables<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    tables: Vec<Table>,
) -> Result<(), DbErr> {
    let existing = search!(sanction_table::Entity => GuildId eq guild_id)
        .into_select()
        .all(db)
        .await?;
    let kept: HashSet<&str> = tables
        .iter()
        .filter_map(|table| table.id.as_deref())
        .collect();
    let gone = existing.iter().map(|table| table.id.as_str());
    let gone: Vec<&str> = gone.filter(|id| !kept.contains(id)).collect();
    if !gone.is_empty() {
        sanction_table::Entity::delete_many()
            .filter(sanction_table::Column::Id.is_in(gone))
            .exec(db)
            .await?;
    }

    let existing: HashMap<&str, &sanction_table::Model> = existing
        .iter()
        .map(|table| (table.id.as_str(), table))
        .collect();
    let mut tiers_of: HashMap<String, Vec<Tier>> = HashMap::new();
    for Table { id, name, tiers } in tables {
        // An identifier the server doesn't have makes a new table.
        let known = id.as_deref().and_then(|id| existing.get(id).copied());
        let table_id = if let Some(table) = known {
            if table.name != name {
                let mut renamed = table.clone().into_active_model();
                renamed.name = Set(name);
                renamed.updated_at = Set(now());
                renamed.update(db).await?;
            }
            table.id.clone()
        } else {
            let added = sanction_table::ActiveModel {
                guild_id: Set(guild_id.to_string()),
                name: Set(name),
                ..Default::default()
            };
            added.insert(db).await?.id
        };
        // For a table sent twice, the last tiers count.
        tiers_of.insert(table_id, tiers);
    }
    if !tiers_of.is_empty() {
        let ids = tiers_of.keys().map(String::as_str);
        sanction_tier::Entity::delete_many()
            .filter(sanction_tier::Column::TableId.is_in(ids))
            .exec(db)
            .await?;
    }
    let tiers: Vec<(String, Tier)> = tiers_of
        .into_iter()
        .flat_map(|(id, tiers)| tiers.into_iter().map(move |tier| (id.clone(), tier)))
        .collect();
    let mut tiers = tiers.into_iter().peekable();
    while tiers.peek().is_some() {
        let added = tiers.by_ref().take(TIERS_AT_ONCE);
        let added = added.map(|(table_id, tier)| sanction_tier::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            table_id: Set(table_id),
            level: Set(tier.level),
            action: Set(tier.action),
            duration_seconds: Set(tier.duration_seconds),
            weight: Set(tier.weight),
            custom_reason: Set(tier.custom_reason),
            updated_at: Set(now()),
            ..Default::default()
        });
        sanction_tier::Entity::insert_many(added)
            .exec_without_returning(db)
            .await?;
    }
    Ok(())
}
