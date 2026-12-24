//! Adds the sanctions another bot kept, read in its file by the page. They are
//! history: no one is told, and nothing happens on Discord.
use runique::prelude::serde_json::Value;
use runique::{prelude::*, translation::t, utils::aliases::ADb};
use sea_query::{ExprTrait, OnConflict};

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::now,
        format::is_discord_id,
        response::Failure,
        sent_values::{date, text},
    },
    entities::{
        dashboard_audit_log as log, guild_daily_stat as stat, member_profile as profile,
        sanction::{ActiveModel, Column, Entity, SanctionStatus, SanctionType},
    },
    guild::{access::InGuild, journal, network::data_server},
};

const MOST_ROWS: usize = 1000;
/// The same sanction given this close to another one is the same.
const SAME_WITHIN: chrono::Duration = chrono::Duration::seconds(60);

/// What became of the rows.
#[derive(Default)]
pub struct Imported {
    pub added: usize,
    pub already_there: usize,
    pub refused: usize,
}

/// A row that can be added.
struct Row {
    kind: SanctionType,
    target_id: String,
    target_tag: String,
    moderator_id: String,
    moderator_tag: String,
    reason: String,
    created_at: NaiveDateTime,
    /// For a sanction that ends.
    seconds: Option<i32>,
}

impl Row {
    fn of(sent: &Value, member: &InGuild) -> Option<Self> {
        let session = &member.session;
        let read = |name: &str| text(sent.get(name));
        let or = |text: &str, usual: &str| match text {
            "" => usual.to_string(),
            text => text.to_string(),
        };
        let kind = read("type").to_uppercase().parse::<SanctionType>().ok()?;
        if matches!(kind, SanctionType::Jail) {
            return None;
        }
        let target_id = Some(read("targetUserId")).filter(|id| is_discord_id(id))?;
        let created_at = date(sent.get("createdAt")?)?;
        let moderator_id = Some(read("moderatorUserId")).filter(|id| is_discord_id(id));
        let moderator_id = moderator_id.unwrap_or(&session.user_id);
        let unnamed = if moderator_id == session.user_id {
            session.username.as_str()
        } else {
            "Import"
        };
        let ends = matches!(kind, SanctionType::Timeout | SanctionType::TempBan);
        let seconds = sent["durationSeconds"]
            .as_f64()
            .filter(|seconds| ends && *seconds >= 1.0);
        Some(Self {
            kind,
            target_tag: or(read("targetTag"), target_id),
            target_id: target_id.to_string(),
            moderator_tag: or(read("moderatorTag"), unnamed),
            moderator_id: moderator_id.to_string(),
            reason: or(read("reason"), "Sanction importée (raison non renseignée)."),
            created_at,
            seconds: seconds.map(|seconds| seconds as i32),
        })
    }

    /// Whether the server already has it.
    async fn is_known(&self, db: &ADb, data_id: &str) -> Result<bool, DbErr> {
        let (after, before) = (self.created_at - SAME_WITHIN, self.created_at + SAME_WITHIN);
        let same = Entity::find()
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::Kind.eq(self.kind.clone()))
            .filter(Column::TargetUserId.eq(self.target_id.as_str()))
            .filter(Column::Reason.eq(self.reason.as_str()))
            .filter(Column::CreatedAt.between(after, before))
            .count(db)
            .await?;
        Ok(same > 0)
    }

    async fn add(&self, db: &ADb, data_id: &str, source: &str) -> Result<(), DbErr> {
        let ends_at = self
            .seconds
            .map(|seconds| self.created_at + chrono::Duration::seconds(seconds.into()));
        let still_runs = ends_at.is_some_and(|end| end > now());
        let row = ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.to_string()),
            kind: Set(self.kind.clone()),
            status: Set(if still_runs {
                SanctionStatus::Active
            } else {
                SanctionStatus::Resolved
            }),
            target_user_id: Set(self.target_id.clone()),
            target_tag: Set(Some(self.target_tag.clone())),
            moderator_user_id: Set(self.moderator_id.clone()),
            moderator_tag: Set(Some(self.moderator_tag.clone())),
            reason: Set(self.reason.clone()),
            duration_seconds: Set(self.seconds),
            expires_at: Set(ends_at),
            next_action_at: Set(ends_at.filter(|_| still_runs)),
            resolved_at: Set((!still_runs).then(|| ends_at.unwrap_or(self.created_at))),
            resolution_note: Set(Some(if source.is_empty() {
                "Sanction importée depuis un fichier externe.".to_string()
            } else {
                format!("Sanction importée depuis {source}.")
            })),
            created_at: Set(self.created_at),
            updated_at: Set(now()),
            ..Default::default()
        };
        Entity::insert(row).exec_without_returning(db).await?;
        Ok(())
    }

    fn log(&self, guild_id: &str, source: &str) -> log::ActiveModel {
        let target = format!("{} ({})", self.target_tag, self.target_id);
        let mut details = format!(
            "Type: {} | Cible: {target} | Modérateur: {} | Raison: {}",
            self.kind.db_value(),
            self.moderator_tag,
            self.reason
        );
        if !source.is_empty() {
            details.push_str(&format!(" | Source: {source}"));
        }
        log::ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(guild_id.to_string()),
            user: Set(format!("{} ({})", self.moderator_tag, self.moderator_id)),
            action: Set("Sanction - Import".to_string()),
            context: Set(target),
            module: Set("Modération".to_string()),
            event_type: Set("Manuel".to_string()),
            details: Set(details),
            date_iso: Set(now()),
            ..Default::default()
        }
    }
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
    let data_id = data_server(db, &member.guild_id).await;
    let source = source.trim();

    let mut imported = Imported::default();
    let mut added = Vec::new();
    for sent in rows {
        let Some(row) = Row::of(sent, member) else {
            imported.refused += 1;
            continue;
        };
        if row.is_known(db, &data_id).await? {
            imported.already_there += 1;
        } else if let Err(error) = row.add(db, &data_id, source).await {
            tracing::warn!(%error, "sanction non importée");
            imported.refused += 1;
        } else {
            imported.added += 1;
            added.push(row);
        }
    }

    // The sanctions are there, whether what follows them is or not.
    if let Err(error) = tell_of(db, member, &data_id, &added, source).await {
        tracing::warn!(%error, "suites d'un import de sanctions non écrites");
    }
    let from = if source.is_empty() {
        String::new()
    } else {
        format!(" depuis {source}")
    };
    let details = format!(
        "{} sanction(s) importée(s){from}, {} doublon(s) ignoré(s), {} erreur(s).",
        imported.added, imported.already_there, imported.refused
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
/// sanctioned.
async fn tell_of(
    db: &ADb,
    member: &InGuild,
    data_id: &str,
    added: &[Row],
    source: &str,
) -> Result<(), DbErr> {
    if added.is_empty() {
        return Ok(());
    }
    let guild_id = member.guild_id.as_str();
    let lines = added.iter().map(|row| row.log(guild_id, source));
    log::Entity::insert_many(lines)
        .exec_without_returning(db)
        .await?;
    count(db, guild_id, added).await?;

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
            guild_id: Set(data_id.to_string()),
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
        .exec_without_returning(db)
        .await?;
    Ok(())
}

/// Adds them to the counts of the day, which the bot writes in its own time zone.
async fn count(db: &ADb, guild_id: &str, added: &[Row]) -> Result<(), DbErr> {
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
    let day = chrono::Local::now().format("%Y-%m-%d").to_string();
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
        .exec_without_returning(db)
        .await?;
    Ok(())
}
