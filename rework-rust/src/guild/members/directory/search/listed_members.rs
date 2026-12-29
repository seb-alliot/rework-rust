//! The members of a page, from the database and from the directory.
use runique::sea_orm::Condition;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::{Asked, moderation_marks::Marks};
use crate::directory::identities::{Identity, keep_names};
use base_cache::member_directory;
use base_discord_people::presence_status::PresenceStatus;
use base_writing::format::IsoDate;
use entities_servers::member_profile::{Column, Entity};
use sea_query::{Asterisk, Func};

/// The columns read, in the order `shown` takes them.
pub(super) type Row = (
    String,
    Option<String>,
    Option<String>,
    Option<String>,
    bool,
    NaiveDateTime,
    i32,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
    bool,
);

/// A member as the list shows them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ListedMember {
    pub(super) presence_status: Option<PresenceStatus>,
    pub(super) id: String,
    pub(super) display_name: String,
    pub(super) username: String,
    /// Whether anyone knows their name but Discord.
    pub(super) is_named: bool,
    pub(super) avatar_url: Option<String>,
    pub(super) is_bot: bool,
    pub(super) last_seen_at: Option<IsoDate>,
    pub(super) message_count: i32,
    pub(super) guild_joined_at: Option<IsoDate>,
    pub(super) guild_left_at: Option<IsoDate>,
    pub(super) is_on_server: bool,
    /// Missing for who has nothing to tell.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) moderation: Option<Marks>,
}

pub(super) async fn one_page(
    db: &ADb,
    data_id: &str,
    asked: &Asked,
    skipped: u64,
    size: u64,
) -> Result<Vec<Row>, DbErr> {
    let (column, order) = asked.order();
    Entity::find()
        .select_only()
        .columns([
            Column::UserId,
            Column::Username,
            Column::DisplayName,
            Column::AvatarUrl,
            Column::IsBot,
            Column::LastSeenAt,
            Column::MessageCount,
            Column::GuildJoinedAt,
            Column::GuildLeftAt,
            Column::PresenceTrackingOptOut,
        ])
        .filter(Column::GuildId.eq(data_id))
        .filter(asked.matching())
        .order_by(column, order)
        .offset(skipped)
        .limit(size)
        .into_tuple()
        .all(db)
        .await
}

/// The members of a page, completed with what the bot last saw of them. The
/// names found that way are written in the database: the search needs them.
pub(super) async fn listed_with_directory(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    rows: Vec<Row>,
) -> Vec<ListedMember> {
    let mut nameless = Vec::new();
    let mut followed = Vec::new();
    for (user_id, username, _, _, _, _, _, _, left, is_refused) in &rows {
        if !is_written(username.as_ref()) {
            nameless.push(user_id.as_str());
        }
        if left.is_none() && !is_refused {
            followed.push(user_id.as_str());
        }
    }
    let (met, presences) = tokio::join!(
        member_directory::members(engine, guild_id, &nameless),
        member_directory::presences(engine, guild_id, &followed),
    );
    let found: HashMap<String, Identity> = met
        .iter()
        .map(|(user_id, member)| (user_id.clone(), Identity::met(member)))
        .collect();
    keep_names(engine, data_id.to_string(), &found);
    rows.into_iter()
        .map(|row| {
            let (identity, presence) = (found.get(&row.0), presences.get(&row.0).copied());
            listed(row, identity, presence)
        })
        .collect()
}

fn is_written(name: Option<&String>) -> bool {
    name.is_some_and(|name| !name.is_empty())
}

/// The counters above the list.
pub(super) struct Counts {
    pub(super) found: i64,
    pub(super) on_server: i64,
    pub(super) left: i64,
    pub(super) bots: i64,
}

/// The four counters in one reading of the server's members.
pub(super) async fn counted(db: &ADb, data_id: &str, asked: &Asked) -> Result<Counts, DbErr> {
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let on_server = Condition::all().add(Column::GuildLeftAt.is_null());
    let left = Condition::all().add(Column::GuildLeftAt.is_not_null());
    let bots = Condition::all().add(Column::IsBot.eq(true));
    let counts: Option<(i64, i64, i64, i64)> = Entity::find()
        .select_only()
        .expr_as(count(asked.matching()), "found")
        .expr_as(count(on_server), "on_server")
        .expr_as(count(left), "left_server")
        .expr_as(count(bots), "bots")
        .filter(Column::GuildId.eq(data_id))
        .into_tuple()
        .one(db)
        .await?;
    let (found, on_server, left, bots) = counts.unwrap_or_default();
    Ok(Counts {
        found,
        on_server,
        left,
        bots,
    })
}

/// `identity` names a member the database doesn't; `presence` is `None` for
/// who is unknown or refuses to be followed.
fn listed(
    (user_id, username, display_name, avatar_url, is_bot, seen, messages, joined, left, _): Row,
    identity: Option<&Identity>,
    presence: Option<PresenceStatus>,
) -> ListedMember {
    let is_named = is_written(username.as_ref()) || identity.is_some();
    let display_name = display_name.or_else(|| Some(identity?.display_name.clone()));
    let avatar_url = avatar_url.or_else(|| identity?.avatar_url.clone());
    let username = username
        .filter(|name| !name.is_empty())
        .or_else(|| Some(identity?.username.clone()))
        .unwrap_or_else(|| t("api.member_unknown").to_string());
    let presence = match left {
        Some(_) => Some(PresenceStatus::Left),
        None => presence,
    };
    ListedMember {
        presence_status: presence,
        id: user_id,
        display_name: display_name.unwrap_or_else(|| username.clone()),
        username,
        is_named,
        avatar_url,
        is_bot,
        last_seen_at: Some(IsoDate(seen)),
        message_count: messages,
        guild_joined_at: joined.map(IsoDate),
        guild_left_at: left.map(IsoDate),
        is_on_server: left.is_none(),
        moderation: None,
    }
}
