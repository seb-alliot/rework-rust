//! The members of a page, from the database and from the directory.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};
use sea_orm::Condition;

use super::Asked;
use crate::directory::identities::{Identity, keep_names};
use base::{
    cache::member_directory, common::writing::format::iso_date,
    discord::people::presence_status::PresenceStatus,
};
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
) -> Vec<Value> {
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
            member_as_json(row, identity, presence)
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
fn member_as_json(
    (user_id, username, display_name, avatar_url, is_bot, seen, messages, joined, left, _): Row,
    identity: Option<&Identity>,
    presence: Option<PresenceStatus>,
) -> Value {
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
    json!({
        "presenceStatus": presence,
        "id": user_id,
        "displayName": display_name.unwrap_or_else(|| username.clone()),
        "username": username,
        "isNamed": is_named,
        "avatarUrl": avatar_url,
        "isBot": is_bot,
        "lastSeenAt": iso_date(&seen),
        "messageCount": messages,
        "guildJoinedAt": joined.as_ref().map(iso_date),
        "guildLeftAt": left.as_ref().map(iso_date),
        "isOnServer": left.is_none(),
    })
}
