//! `POST /leveling/import`: the ranking of another bot, from the lines sent or read
//! at the other bot's (`?source=`). It replaces what the members have: with
//! `?dry_run=1`, the same report is given and nothing is written.
//!
//! Reading captures (`/leveling/import/extract`) stays with the bot.
mod reading;
mod rows;
mod sources;

use runique::prelude::serde_json::{Value, json};
use runique::sea_orm::TransactionTrait;
use runique::{prelude::*, translation::t};
use sea_query::OnConflict;

use super::{LEVELING, Right, enter_to_change};
use base_database::db::now;
use base_discord::server_content::server;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use entities_progression::member_level::{ActiveModel, Column, Entity};
use guild_core::{
    access::Own,
    journal,
    network::{data_server, data_server_of},
};
use guild_progression::levels::{LevelSettings, reward_roles};
use reading::Progress;
use rows::{Identities, Imported, Matched, RefusedRow, Row};
use sources::Source;

/// A statement only takes so many values.
const MEMBERS_AT_ONCE: usize = 1000;
/// Between two members whose roles are given: Discord slows down who hurries.
const PAUSE: Duration = Duration::from_millis(250);

#[derive(Deserialize)]
pub struct Asked {
    source: Option<String>,
    dry_run: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportAnswer {
    pub success: bool,
    pub dry_run: bool,
    pub imported_count: usize,
    pub failed_count: usize,
    pub failed_members: Vec<RefusedRow>,
    pub left_count: usize,
    pub created_count: usize,
    pub level_change_count: usize,
    pub xp_lowered_count: usize,
}

pub async fn import(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member, LEVELING, Right::Configure).await?;
    let guild_id = member.guild_id.as_str();
    let source = match asked.source.as_deref().map(Source::named) {
        Some(None) => return Err(bad_request("api.level_import_source_unknown")),
        source => source.flatten(),
    };
    let mut refused = Vec::new();
    let rows: Vec<Row> = if let Some(source) = source {
        let api_key = sent["apiKey"].as_str().unwrap_or_default().trim();
        let progress = reading::progress(source, guild_id, api_key).map_err(|why| {
            let status = StatusCode::INTERNAL_SERVER_ERROR;
            Failure::refused(status, &why.said(source))
        })?;
        match progress {
            Progress::Read(members) => members.iter().map(Row::from).collect(),
            // Asked again until it is read.
            Progress::Reading(fetched) => {
                let pending = json!({ "pending": true, "fetched": fetched });
                return Ok((StatusCode::ACCEPTED, Json(pending)).into_response());
            }
        }
    } else {
        let Value::Array(lines) = &sent else {
            return Err(bad_request("api.level_import_list_expected"));
        };
        let rows = lines.iter().map(Row::sent);
        rows.filter_map(|row| row.map_err(|why| refused.push(why)).ok())
            .collect()
    };

    let data_id = data_server_of(db, guild_id, Entity).await;
    let settings = LevelSettings::read(db, guild_id).await?;
    let member_data_id = data_server(db, guild_id).await;
    let identities = Identities::read(db, guild_id, &member_data_id).await?;
    let Matched {
        imported,
        refused: unknown,
        left,
    } = identities.matched(rows, &settings.curve);
    refused.extend(unknown);
    let replaced = Replaced::count(db, &data_id, &imported).await?;
    let is_dry = asked.dry_run.as_deref() == Some("1");
    let answer = ImportAnswer {
        success: true,
        dry_run: is_dry,
        imported_count: imported.len(),
        failed_count: refused.len(),
        failed_members: refused,
        left_count: left,
        created_count: replaced.created,
        level_change_count: replaced.level_changes,
        xp_lowered_count: replaced.xp_lowered,
    };
    if is_dry {
        return Ok(Json(answer).into_response());
    }

    let imported = once_each(imported);
    write(db, &data_id, &imported).await?;
    if let Some(source) = source {
        reading::forget(source, guild_id);
    }
    forget_server_at_once(&engine, guild_id).await;
    let details = format!(
        "Importation réussie de {} membres (échec: {}){}",
        answer.imported_count,
        answer.failed_count,
        source.map_or(String::new(), |source| format!(" depuis {}", source.name())),
    );
    journal::note_by_hand(db, &member, "Leveling", "Import de classement", &details).await;
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        give_roles(&engine.db, &guild_id, &imported, settings.stacks_roles).await;
    });
    Ok(Json(answer).into_response())
}

fn bad_request(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &t(why))
}

/// What an import replaces: another bot's ranking may lower levels without anyone
/// seeing it.
#[derive(Default)]
struct Replaced {
    created: usize,
    level_changes: usize,
    xp_lowered: usize,
}

impl Replaced {
    async fn count(db: &ADb, data_id: &str, imported: &[Imported]) -> Result<Self, DbErr> {
        let mut replaced = Self::default();
        for batch in imported.chunks(MEMBERS_AT_ONCE) {
            let user_ids = batch.iter().map(|member| member.user_id.as_str());
            let current: Vec<(String, i32, i32)> = Entity::find()
                .select_only()
                .columns([Column::UserId, Column::Xp, Column::Level])
                .filter(Column::GuildId.eq(data_id))
                .filter(Column::UserId.is_in(user_ids))
                .into_tuple()
                .all(db)
                .await?;
            let current: HashMap<&str, (i64, i64)> = current
                .iter()
                .map(|(user_id, xp, level)| (user_id.as_str(), (i64::from(*xp), i64::from(*level))))
                .collect();
            for member in batch {
                let Some((xp, level)) = current.get(member.user_id.as_str()) else {
                    replaced.created += 1;
                    continue;
                };
                replaced.level_changes += usize::from(*level != member.level);
                replaced.xp_lowered += usize::from(member.xp < *xp);
            }
        }
        Ok(replaced)
    }
}

/// Of a member named several times, the last line wins.
fn once_each(imported: Vec<Imported>) -> Vec<Imported> {
    let by_member: HashMap<String, Imported> = imported
        .into_iter()
        .map(|member| (member.user_id.clone(), member))
        .collect();
    by_member.into_values().collect()
}

/// All of them or none: an import stopped halfway would mix two rankings.
async fn write(db: &ADb, data_id: &str, imported: &[Imported]) -> Result<(), DbErr> {
    let transaction = db.begin().await?;
    for batch in imported.chunks(MEMBERS_AT_ONCE) {
        let rows = batch.iter().map(|member| ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.to_string()),
            user_id: Set(member.user_id.clone()),
            // Both fit: the experience is capped far below.
            xp: Set(member.xp as i32),
            level: Set(member.level as i32),
            last_xp_gain: Set(now()),
            ..Default::default()
        });
        Entity::insert_many(rows)
            .on_conflict(
                OnConflict::columns([Column::GuildId, Column::UserId])
                    .update_columns([Column::Xp, Column::Level, Column::LastXpGain])
                    .to_owned(),
            )
            .exec_without_returning(&transaction)
            .await?;
    }
    transaction.commit().await
}

/// Gives each member the roles of their new level, one after the other.
async fn give_roles(db: &ADb, guild_id: &str, imported: &[Imported], stacks: bool) {
    let rewards = match reward_roles::of_server(db, guild_id).await {
        Ok(rewards) => rewards,
        Err(error) => {
            tracing::error!(%error, guild_id, "rôles de niveau illisibles après un import");
            return;
        }
    };
    if rewards.is_empty() {
        return;
    }
    for imported in imported {
        let user_id = imported.user_id.as_str();
        match server::ask_member(guild_id, user_id).await {
            Ok(Some(member)) => {
                let level = imported.level;
                reward_roles::set_for_level(guild_id, &member, &rewards, stacks, level).await;
            }
            // Who left the server has no role to change.
            Ok(None) => {}
            Err(error) => {
                tracing::warn!(%error, guild_id, user_id, "membre illisible, rôles inchangés");
            }
        }
        tokio::time::sleep(PAUSE).await;
    }
}
