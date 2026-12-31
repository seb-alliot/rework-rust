//! Celebrating the members whose birthday it is, once a year on each server. The servers
//! of a network share the dates: each one celebrates those of its own members.
use runique::{
    chrono::{Datelike, TimeDelta},
    prelude::*,
    sea_orm::{Condition, TransactionTrait, TryInsertResult},
};

use super::{Known, rewards};
use crate::{BIRTHDAYS, departures::forget_if_gone};
use base_database::db::now as this_instant;
use base_discord::{Refusal, server_content::server};
use base_scheduling::calendar::next_celebration;
use discord_shared::{checks::failures::Failed, server::servers};
use entities_community_life::{birthday_celebration as celebration, member_birthday as birthday};
use guild_birthdays::{dates::celebrated_on, sharing::servers_sharing};
use guild_core::{language, network::data_servers};

/// Who was celebrated already: the server, the member, the year.
type Celebrated = HashSet<(String, String, i32)>;

/// The party of a server.
pub struct Party<'a> {
    pub engine: &'a AEngine,
    pub guild_id: &'a str,
    /// The server that keeps the dates, the purses and the levels.
    pub data_id: &'a str,
    /// All those that share them, this one included.
    pub servers: &'a [String],
    pub known: &'a Known,
}

pub async fn hold(engine: &AEngine, now: DateTime<Utc>) -> Result<(), Failed> {
    let db = &engine.db;
    // Somewhere on Earth it is still yesterday, or already tomorrow.
    let days = [-1, 0, 1].map(|ahead| (now + TimeDelta::days(ahead)).date_naive());
    let dates = days.iter().fold(Condition::any(), |dates, day| {
        dates.add(celebrated_on(*day))
    });
    let mut by_server: HashMap<String, Vec<birthday::Model>> = HashMap::new();
    for row in birthday::Entity::find().filter(dates).all(db).await? {
        by_server.entry(row.guild_id.clone()).or_default().push(row);
    }
    // A server that joined a network uses its dates, no longer the ones it had.
    let data_ids: Vec<&str> = by_server.keys().map(String::as_str).collect();
    let used = data_servers(db, &data_ids).await;
    by_server.retain(|id, _| used.get(id) == Some(id));
    if by_server.is_empty() {
        return Ok(());
    }

    let data_ids: Vec<&str> = by_server.keys().map(String::as_str).collect();
    let sharing = servers_sharing(db, &data_ids).await?;
    let guild_ids: Vec<&str> = sharing.values().flatten().map(String::as_str).collect();
    let user_ids: HashSet<&str> = by_server
        .values()
        .flatten()
        .map(|row| row.user_id.as_str())
        .collect();
    let years: HashSet<i32> = days.iter().map(Datelike::year).collect();
    let (known, celebrated) = tokio::try_join!(
        Known::of(db, &guild_ids),
        search!(celebration::Entity => GuildId in (guild_ids), UserId in (user_ids), Year in (years))
            .into_select()
            .select_only()
            .columns([
                celebration::Column::GuildId,
                celebration::Column::UserId,
                celebration::Column::Year,
            ])
            .into_tuple::<(String, String, i32)>()
            .all(db),
    )?;
    let celebrated: Celebrated = celebrated.into_iter().collect();

    for (data_id, servers) in &sharing {
        let rows = by_server
            .get(data_id)
            .map(Vec::as_slice)
            .unwrap_or_default();
        for guild_id in servers {
            if !servers::is_served_here(guild_id) {
                continue;
            }
            let party = Party {
                engine,
                guild_id,
                data_id,
                servers,
                known: &known,
            };
            if let Err(failure) = party.celebrate(rows, &celebrated, now).await {
                tracing::error!(%failure, guild_id, "anniversaires non fêtés");
            }
        }
    }
    Ok(())
}

impl Party<'_> {
    async fn celebrate(
        &self,
        rows: &[birthday::Model],
        celebrated: &Celebrated,
        now: DateTime<Utc>,
    ) -> Result<(), Failed> {
        let Self {
            engine, guild_id, ..
        } = *self;
        let db = &engine.db;
        let (today, hour) = self.known.clock(guild_id, now);
        let year = today.year();
        let is_done = |row: &birthday::Model| {
            // The date is shared: its year only speaks for a server alone.
            let is_dated = self.servers.len() == 1 && row.last_celebrated_year == Some(year);
            is_dated || celebrated.contains(&(guild_id.to_string(), row.user_id.clone(), year))
        };
        let due: Vec<&birthday::Model> = rows
            .iter()
            .filter(|row| next_celebration(row.day, row.month, today) == Some(today))
            .filter(|row| !is_done(row))
            .collect();
        let settings = self.known.settings(guild_id);
        // Late rather than never: past its hour, the party stays due for the day.
        let is_time = hour >= settings.map_or(0, |settings| settings.announce_hour);
        if due.is_empty() || !is_time || !servers::runs(engine, guild_id, BIRTHDAYS).await? {
            return Ok(());
        }
        let found = server::server(guild_id).await.map_err(Refusal::from)?;
        let Some(server) = (*found).as_ref() else {
            return Ok(());
        };
        let lang = language::spoken_on(db, guild_id).await;

        for row in due {
            let found = match server::member(guild_id, &row.user_id).await {
                Ok(found) => found,
                Err(error) => {
                    // Celebrated at the next pass.
                    tracing::warn!(%error, guild_id, "membre à fêter illisible");
                    continue;
                }
            };
            let Some(member) = (*found).as_ref() else {
                // They left while the bot didn't see the server.
                forget_if_gone(db, self.data_id, self.servers, None, &row.user_id).await?;
                continue;
            };
            if claim(db, guild_id, row, year).await? {
                rewards::give(self, server, member, year, lang).await;
            }
        }
        Ok(())
    }
}

/// Notes the party before anything is given: neither the next pass nor a date written
/// again celebrates twice. `false` when it was noted already.
async fn claim(db: &ADb, guild_id: &str, row: &birthday::Model, year: i32) -> Result<bool, DbErr> {
    use celebration::Column::{GuildId, UserId, Year};

    let transaction = db.begin().await?;
    let noted = celebration::Entity::insert_many([celebration::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        user_id: Set(row.user_id.clone()),
        year: Set(year),
        created_at: Set(this_instant()),
        ..Default::default()
    }])
    .on_conflict_do_nothing_on([GuildId, UserId, Year])
    .exec_without_returning(&transaction)
    .await?;
    birthday::Entity::update_many()
        .col_expr(birthday::Column::LastCelebratedYear, Expr::value(year))
        .filter(birthday::Column::Id.eq(row.id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(matches!(noted, TryInsertResult::Inserted(rows) if rows > 0))
}
