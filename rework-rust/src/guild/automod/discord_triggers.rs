//! `GET /automod/discord-events?days=&userId=&ruleId=&limit=&offset=`: what
//! Discord's own AutoMod stopped, by rule and by member over the same days.
use runique::prelude::Serialize;
use std::cmp::Reverse;

use runique::prelude::serde_json::Value;
use runique::{prelude::*, utils::aliases::ADb};

pub use super::check_read;
use base_database::{db::now, whole_row::whole_row};
use base_discord_people::identities::{self, Identity};
use base_web::response::Failure;
use base_writing::sent_values::leading_number;
use entities_protection::discord_auto_mod_event::{Column, Entity, Model};
use guild_core::access::InGuild;

const USUAL_DAYS: i64 = 7;
const MOST_DAYS: i64 = 90;
const USUAL_PAGE: i64 = 50;
const LARGEST_PAGE: i64 = 100;
const MOST_RULES: usize = 20;
const MOST_MEMBERS: u64 = 5;
const AVATAR_SIZE: u16 = 64;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Asked {
    days: String,
    limit: String,
    offset: String,
    user_id: String,
    rule_id: String,
}

/// The number asked, `usual` for none or zero, within 1 and `most`.
fn asked_number(sent: &str, usual: i64, most: i64) -> i64 {
    leading_number(sent)
        .filter(|number| *number != 0)
        .unwrap_or(usual)
        .clamp(1, most)
}

/// The events since then, of the member and the rule asked.
fn triggers_since(guild_id: &str, start: NaiveDateTime, asked: &Asked) -> Select<Entity> {
    let mut events = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::CreatedAt.gte(start));
    let (user_id, rule_id) = (asked.user_id.trim(), asked.rule_id.trim());
    if !user_id.is_empty() {
        events = events.filter(Column::UserId.eq(user_id));
    }
    if !rule_id.is_empty() {
        events = events.filter(Column::RuleId.eq(rule_id));
    }
    events
}

/// The events between two instants, the latest first, `most` at the most. They are
/// read over the last 90 days only.
pub async fn between(
    db: &ADb,
    guild_id: &str,
    (from, to): (DateTime<Utc>, DateTime<Utc>),
    most: u64,
) -> Result<Vec<Model>, DbErr> {
    let oldest = now() - chrono::TimeDelta::days(MOST_DAYS);
    Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .filter(Column::CreatedAt.gte(from.naive_utc().max(oldest)))
        .filter(Column::CreatedAt.lt(to.naive_utc()))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(most)
        .all(db)
        .await
}

/// The event `id` of the server.
pub async fn find(db: &ADb, guild_id: &str, id: &str) -> Result<Option<Model>, DbErr> {
    search!(Entity => Id eq id, GuildId eq guild_id)
        .first(db)
        .await
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMember<'a> {
    pub user_id: &'a str,
    pub name: &'a str,
    pub avatar: Option<&'a str>,
}

/// Someone nobody knows keeps their identifier for a name.
fn shown_member<'a>(user_id: &'a str, known: &'a HashMap<String, Identity>) -> ShownMember<'a> {
    let identity = known.get(user_id);
    ShownMember {
        user_id,
        name: identity.map_or(user_id, |identity| identity.name.as_str()),
        avatar: identity.and_then(|identity| identity.avatar_url.as_deref()),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscordTriggersAnswer<'a> {
    pub days: i64,
    pub total: i64,
    pub events: Vec<ShownTrigger<'a>>,
    pub by_rule: Vec<ListedByRule<'a>>,
    pub top_users: Vec<StoppedMember<'a>>,
}

/// An event, with all its row, and who set it off.
#[derive(Serialize)]
pub struct ShownTrigger<'a> {
    #[serde(flatten)]
    pub row: Value,
    pub user: ShownMember<'a>,
}

#[derive(Serialize)]
pub struct StoppedMember<'a> {
    #[serde(flatten)]
    pub member: ShownMember<'a>,
    pub count: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedByRule<'a> {
    pub rule_id: &'a str,
    pub rule_name: &'a str,
    pub managed: bool,
    pub count: i64,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    check_read(db, &member).await?;
    // Each server keeps its own journal, even inside a network.
    let guild_id = member.guild_id.as_str();
    let days = asked_number(&asked.days, USUAL_DAYS, MOST_DAYS);
    let page = asked_number(&asked.limit, USUAL_PAGE, LARGEST_PAGE);
    let offset = leading_number(&asked.offset).unwrap_or(0);
    let start = now() - chrono::TimeDelta::days(days);

    let events = triggers_since(guild_id, start, &asked)
        .order_by_desc(Column::CreatedAt)
        .limit(page.unsigned_abs())
        .offset(u64::try_from(offset).unwrap_or(0))
        .all(db);
    let by_rule = triggers_since(guild_id, start, &asked)
        .select_only()
        .columns([Column::RuleId, Column::RuleName, Column::Managed])
        .column_as(Column::Id.count(), "events")
        .group_by(Column::RuleId)
        .group_by(Column::RuleName)
        .group_by(Column::Managed)
        .into_tuple::<(String, String, bool, i64)>()
        .all(db);
    let by_member = triggers_since(guild_id, start, &asked)
        .select_only()
        .column(Column::UserId)
        .column_as(Column::Id.count(), "events")
        .group_by(Column::UserId)
        .order_by_desc(Column::Id.count())
        .order_by_asc(Column::UserId)
        .limit(MOST_MEMBERS)
        .into_tuple::<(String, i64)>()
        .all(db);
    let (events, mut by_rule, by_member) = tokio::try_join!(events, by_rule, by_member)?;

    // Every event has a rule, and a server has few of them: their counts give
    // the total.
    let total: i64 = by_rule.iter().map(|(.., events)| events).sum();
    by_rule.sort_by_key(|(.., events)| Reverse(*events));
    by_rule.truncate(MOST_RULES);
    let mut user_ids: Vec<&str> = events
        .iter()
        .map(|event| event.user_id.as_str())
        .chain(by_member.iter().map(|(user_id, _)| user_id.as_str()))
        .collect();
    user_ids.sort_unstable();
    user_ids.dedup();
    let known = identities::of_members(db, guild_id, &user_ids, AVATAR_SIZE).await?;

    let shown = events
        .iter()
        .map(|event| ShownTrigger {
            row: whole_row(event),
            user: shown_member(&event.user_id, &known),
        })
        .collect();
    let by_rule: Vec<_> = by_rule
        .iter()
        .map(|(rule_id, rule_name, managed, count)| ListedByRule {
            rule_id,
            rule_name,
            managed: *managed,
            count: *count,
        })
        .collect();
    let top_members = by_member
        .iter()
        .map(|(user_id, count)| StoppedMember {
            member: shown_member(user_id, &known),
            count: *count,
        })
        .collect();
    Ok(Json(DiscordTriggersAnswer {
        days,
        total,
        events: shown,
        by_rule,
        top_users: top_members,
    })
    .into_response())
}
