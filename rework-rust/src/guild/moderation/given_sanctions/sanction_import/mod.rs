//! Adds the sanctions another bot kept, read in its file by the page. They are
//! history: no one is told, and nothing happens on Discord.
mod imported_row;

use runique::sea_orm::{DatabaseTransaction, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::t,
};

use base_database::db::now;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use entities_measures::guild_daily_stat as stat;
use entities_sanctions::sanction::{self, SanctionType};
use entities_servers::member_profile as profile;
use entities_settings::dashboard_audit_log as log;
use guild_core::{
    access::InGuild,
    journal, language,
    network::{data_server, data_server_of},
};
use imported_row::{Known, Place, Row};
use sea_query::{ExprTrait, OnConflict};

const MOST_ROWS: usize = 1000;

/// What became of the rows.
#[derive(Default)]
pub struct Imported {
    pub added: usize,
    pub already_there: usize,
    /// The place of each in the file, and why.
    pub refused: Vec<(usize, String)>,
}

/// Adds `rows`, kept by `source` when it is named: the ones the server already has
/// are left out, and so are those that can't be read. Whoever calls it has gone
/// through [`super::sanction_changes::check_moderation`].
pub async fn add(
    engine: &AEngine,
    member: &InGuild,
    rows: &Value,
    source: &str,
) -> Result<Imported, Failure> {
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    let rows = rows.as_array().filter(|rows| !rows.is_empty());
    let rows = rows.ok_or_else(|| refused("api.sanction_import_empty"))?;
    if rows.len() > MOST_ROWS {
        return Err(refused("api.sanction_import_too_many"));
    }
    let db = &engine.db;
    let data_id = data_server_of(db, &member.guild_id, sanction::Entity).await;
    let source = source.trim();
    let lang = language::spoken_on(db, &member.guild_id).await;

    let mut imported = Imported::default();
    let mut read = Vec::with_capacity(rows.len());
    for (index, sent) in rows.iter().enumerate() {
        match Row::of((index, sent), member, lang) {
            Ok(row) => read.push(row),
            Err(why) => imported.refused.push((index, why)),
        }
    }
    let readable = read.len();
    let mut known = Known::of(db, &data_id, &read).await?;
    let new: Vec<Row> = read.into_iter().filter(|row| known.is_new(row)).collect();
    imported.already_there = readable - new.len();

    let place = Place {
        guild_id: &member.guild_id,
        data_id: &data_id,
        source,
        lang,
    };
    let added = match Row::add_all(db, &new, &place).await {
        Ok(()) => new,
        // One bad row refuses them all: each is then tried on its own.
        Err(error) => {
            tracing::warn!(%error, "import groupé refusé, sanctions ajoutées une par une");
            let mut added = Vec::with_capacity(new.len());
            for row in new {
                if let Err(error) = row.add(db, &place).await {
                    tracing::warn!(%error, "sanction non importée");
                    let why = t("api.unknown_error").into_owned();
                    imported.refused.push((row.index, why));
                } else {
                    added.push(row);
                }
            }
            added
        }
    };
    imported.added = added.len();

    // The sanctions are there, whether what follows them is or not.
    if let Err(error) = record_import(db, member, &added, source).await {
        tracing::warn!(%error, "suites d'un import de sanctions non écrites");
    }
    let from = if source.is_empty() {
        String::new()
    } else {
        format!(" depuis {source}")
    };
    let details = format!(
        "{} sanction(s) importée(s){from}, {} doublon(s) ignoré(s), {} erreur(s).",
        imported.added,
        imported.already_there,
        imported.refused.len()
    );
    let entry = journal::Entry {
        module: "Sanctions",
        action: "Import de sanctions",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(imported)
}

/// A line of the journal for each, the counts of the day and the names of the
/// sanctioned: all of it, or nothing.
async fn record_import(
    db: &ADb,
    member: &InGuild,
    added: &[Row],
    source: &str,
) -> Result<(), DbErr> {
    if added.is_empty() {
        return Ok(());
    }
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let lines = added.iter().map(|row| row.log(guild_id, source));
    let transaction = db.begin().await?;
    log::Entity::insert_many(lines)
        .exec_without_returning(&transaction)
        .await?;
    count(&transaction, guild_id, added).await?;

    // The last name of each.
    let named: HashMap<&str, &str> = added
        .iter()
        .map(|row| (row.target_id.as_str(), row.target_tag.as_str()))
        .collect();
    let profiles = named.into_iter().map(|(user_id, tag)| {
        // The oldest tags still end with `#0000`.
        let username = tag.split('#').next().filter(|name| !name.is_empty());
        profile::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.clone()),
            user_id: Set(user_id.to_string()),
            user_tag: Set(Some(tag.to_string())),
            username: Set(username.map(str::to_string)),
            last_seen_at: Set(now()),
            updated_at: Set(now()),
            ..Default::default()
        }
    });
    profile::Entity::insert_many(profiles)
        .on_conflict(
            OnConflict::columns([profile::Column::GuildId, profile::Column::UserId])
                .update_columns([
                    profile::Column::UserTag,
                    profile::Column::LastSeenAt,
                    profile::Column::UpdatedAt,
                ])
                .to_owned(),
        )
        .exec_without_returning(&transaction)
        .await?;
    transaction.commit().await
}

/// Adds them to the counts of the day, which the bot writes in its own time zone.
async fn count(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    added: &[Row],
) -> Result<(), DbErr> {
    let of = |is_one: fn(&SanctionType) -> bool| {
        let of = added.iter().filter(|row| is_one(&row.kind));
        i32::try_from(of.count()).unwrap_or(i32::MAX)
    };
    let warns = of(|kind| matches!(kind, SanctionType::Warn));
    let kicks = of(|kind| matches!(kind, SanctionType::Kick));
    let timeouts = of(|kind| matches!(kind, SanctionType::Timeout));
    let bans = of(|kind| {
        matches!(
            kind,
            SanctionType::Ban | SanctionType::TempBan | SanctionType::Softban
        )
    });
    let counts = [
        (
            stat::Column::SanctionsCount,
            warns + kicks + timeouts + bans,
        ),
        (stat::Column::WarnsCount, warns),
        (stat::Column::KicksCount, kicks),
        (stat::Column::TimeoutsCount, timeouts),
        (stat::Column::BansCount, bans),
    ];
    let day = runique::chrono::Local::now().format("%Y-%m-%d").to_string();
    let row = stat::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        date_key: Set(day),
        sanctions_count: Set(counts[0].1),
        warns_count: Set(warns),
        kicks_count: Set(kicks),
        timeouts_count: Set(timeouts),
        bans_count: Set(bans),
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut already_counted = OnConflict::columns([stat::Column::GuildId, stat::Column::DateKey]);
    already_counted.update_column(stat::Column::UpdatedAt);
    for (column, more) in counts {
        already_counted.value(column, Expr::col((stat::Entity, column)).add(more));
    }
    stat::Entity::insert(row)
        .on_conflict(already_counted)
        .exec_without_returning(transaction)
        .await?;
    Ok(())
}
