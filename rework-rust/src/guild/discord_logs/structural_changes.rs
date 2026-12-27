//! `/api/dashboard/guilds/{guild_id}/audit-events`: what changed in the
//! messages, members, roles and channels of a server, and who changed it.
//!
//! Changing what is kept stays with the bot: it holds these settings in its
//! memory, and reads them on each event of Discord.
use runique::{
    db::sql_dialect::like_pattern,
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};
use sea_orm::Condition;

use super::{LOGS, journal::Instant};
use base_database::{db::read_column, whole_row::whole_row};
use base_web::response::Failure;
use base_writing::sent_values::{cut_text, date_in};
use entities_measures::{
    audit_event::{Column, Entity, Model},
    audit_logger_config as settings,
};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};

/// The section that opens the page: the module is the journals'.
const ACTIVITY: &str = "activity";

const EVENT_TYPES: [&str; 5] = [
    "MESSAGE_UPDATE",
    "MEMBER_UPDATE",
    "ROLE_UPDATE",
    "CHANNEL_UPDATE",
    "CHANNEL_PERMISSIONS_UPDATE",
];
const USUAL_BY_PAGE: f64 = 25.0;
const MOST_BY_PAGE: f64 = 100.0;
const LONGEST_SEARCH: usize = 100;
const MOST_AUTHORS: u64 = 50;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    pub event_type: String,
    pub executor_id: String,
    pub channel_id: String,
    pub target_id: String,
    pub search: String,
    pub from: String,
    pub to: String,
    pub page: String,
    pub page_size: String,
}

/// Refuses who may not read the changes.
pub async fn check_read(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, LOGS).await?.rights(ACTIVITY);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(ACTIVITY))
    }
}

/// A filter that isn't an identifier is ignored, as an empty one.
fn identifier(sent: &str) -> Option<&str> {
    let is_one = (5..=25).contains(&sent.len()) && sent.bytes().all(|byte| byte.is_ascii_digit());
    is_one.then_some(sent)
}

/// The whole number asked, `usual` for none, zero or what isn't one.
fn number(sent: &str, usual: f64, most: f64) -> u64 {
    let sent = sent.trim().parse::<f64>().ok();
    let sent = sent.filter(|number| number.is_finite() && *number != 0.0);
    sent.unwrap_or(usual).trunc().clamp(1.0, most) as u64
}

impl Asked {
    fn wanted(&self, guild_id: &str) -> Condition {
        let mut wanted = Condition::all().add(Column::GuildId.eq(guild_id));
        if EVENT_TYPES.contains(&self.event_type.as_str()) {
            wanted = wanted.add(Column::EventType.eq(self.event_type.as_str()));
        }
        let named = [
            (Column::ExecutorId, &self.executor_id),
            (Column::ChannelId, &self.channel_id),
            (Column::TargetId, &self.target_id),
        ];
        for (column, sent) in named {
            if let Some(id) = identifier(sent) {
                wanted = wanted.add(column.eq(id));
            }
        }
        if let Some(from) = date_in(&self.from) {
            wanted = wanted.add(Column::CreatedAt.gte(from));
        }
        if let Some(to) = date_in(&self.to) {
            wanted = wanted.add(Column::CreatedAt.lte(to));
        }
        let search = cut_text(self.search.trim(), LONGEST_SEARCH);
        if !search.is_empty() {
            let like = like_pattern("%", search, "%");
            wanted = wanted.add(
                Condition::any()
                    .add(Column::TargetName.ilike(like.clone()))
                    .add(Column::ExecutorName.ilike(like))
                    .add(Column::TargetId.eq(search)),
            );
        }
        wanted
    }
}

/// The changes between two instants, the latest first, `most` at the most.
pub async fn between(
    db: &ADb,
    guild_id: &str,
    (from, to): (Instant, Instant),
    most: u64,
) -> Result<Vec<Model>, DbErr> {
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::CreatedAt.gte(from.naive_utc()))
        .filter(Column::CreatedAt.lt(to.naive_utc()))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(most)
        .all(db)
        .await
}

/// The change `id` of the server.
pub async fn find(db: &ADb, guild_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await
}

/// Whether the bot keeps the changes; it doesn't until someone asks for it.
pub async fn are_kept(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let enabled: Option<bool> = read_column::<settings::Entity, _>(
        db,
        settings::Column::Enabled,
        (settings::Column::GuildId, guild_id),
    )
    .await?;
    Ok(enabled.unwrap_or(false))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StructuralChangesAnswer {
    pub events: Vec<Value>,
    pub total: u64,
    pub page: u64,
    pub page_size: u64,
}

/// `GET /audit-events`: the latest first, a page at a time.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_read(db, &member).await?;
    let page = number(&asked.page, 1.0, f64::from(u32::MAX));
    let page_size = number(&asked.page_size, USUAL_BY_PAGE, MOST_BY_PAGE);
    let wanted = asked.wanted(&member.guild_id);

    let (events, total) = tokio::try_join!(
        Entity::find()
            .filter(wanted.clone())
            .order_by_desc(Column::CreatedAt)
            .offset((page - 1) * page_size)
            .limit(page_size)
            .all(db),
        Entity::find().filter(wanted).count(db),
    )?;
    let events: Vec<Value> = events.iter().map(whole_row).collect();
    Ok(Json(StructuralChangesAnswer {
        events,
        total,
        page,
        page_size,
    })
    .into_response())
}

#[derive(Serialize)]
struct ConfigAnswer<'a> {
    config: Recording<'a>,
}

#[derive(Serialize)]
#[serde(untagged)]
enum Recording<'a> {
    Saved(Value),
    Usual(UsualRecording<'a>),
}

/// What a server that never chose is shown.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct UsualRecording<'a> {
    guild_id: &'a str,
    enabled: bool,
    retention_days: i32,
    capture_messages: bool,
    capture_members: bool,
    capture_roles: bool,
    capture_channels: bool,
    ignored_channel_ids: [&'a str; 0],
    ignored_user_ids: [&'a str; 0],
}

/// `GET /audit-events/config`: what is kept, and for how long.
pub async fn read_settings(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_read(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let saved = settings::Entity::find_by_id(guild_id).one(db).await?;
    let config = match &saved {
        Some(saved) => Recording::Saved(whole_row(saved)),
        None => Recording::Usual(UsualRecording {
            guild_id,
            enabled: false,
            retention_days: 90,
            capture_messages: true,
            capture_members: true,
            capture_roles: true,
            capture_channels: true,
            ignored_channel_ids: [],
            ignored_user_ids: [],
        }),
    };
    Ok(Json(ConfigAnswer { config }).into_response())
}

#[derive(Serialize)]
pub struct ExecutorsAnswer {
    pub executors: Vec<ListedAuthor>,
}

#[derive(Serialize)]
pub struct ListedAuthor {
    pub name: String,
    pub id: String,
    pub count: i64,
}

/// `GET /audit-events/executors`: who changed something, the busiest first.
pub async fn read_authors(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_read(db, &member).await?;
    let authors: Vec<(String, Option<String>, i64)> = Entity::find()
        .select_only()
        .columns([Column::ExecutorId, Column::ExecutorName])
        .column_as(Column::Id.count(), "changes")
        .filter(Column::GuildId.eq(member.guild_id.as_str()))
        .filter(Column::ExecutorId.is_not_null())
        .group_by(Column::ExecutorId)
        .group_by(Column::ExecutorName)
        .order_by_desc(Column::ExecutorId.count())
        .limit(MOST_AUTHORS)
        .into_tuple()
        .all(db)
        .await?;
    let executors = authors
        .into_iter()
        .map(|(id, name, count)| ListedAuthor {
            name: name.unwrap_or_else(|| id.clone()),
            id,
            count,
        })
        .collect();
    Ok(Json(ExecutorsAnswer { executors }).into_response())
}
