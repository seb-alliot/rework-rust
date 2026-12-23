//! `GET /api/dashboard/guilds/{guild_id}/members/search`: the list of the
//! members, from the database. The directory the bot keeps in Redis tells who
//! is online and names those the database doesn't. A member neither names
//! comes with `isNamed: false`: the page asks `/members/identities` who they
//! are once the list is shown, instead of making everyone wait for Discord.
//! Discord is only asked for a name the database doesn't know at all.
use std::time::Duration;

use runique::prelude::serde_json::{Value, json};
use runique::{db::sql_dialect::like_pattern, prelude::*, translation::t, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::{Asterisk, Func, Order};

use super::{
    identities::{Identity, keep_names},
    member_profile::MEMBERS,
};
use crate::{
    cache::member_directory,
    common::{format::iso_date, response::Failure, sent_values::date_in},
    discord::{
        identities::avatar_of,
        presence_status::PresenceStatus,
        server::{self, Member},
    },
    entities::member_profile::{Column, Entity},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
        network::data_server,
    },
};

const USUAL_PAGE: f64 = 24.0;
const LONGEST_PAGE: f64 = 100.0;
/// Past any list of members, and still a number the database can skip.
const LAST_PAGE: f64 = 1_000_000_000.0;
/// How long the page waits for Discord's own search.
const LONGEST_WAIT: Duration = Duration::from_secs(5);
const AVATAR_SIZE: u16 = 128;

/// What to look for. An empty field asks for nothing.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    q: String,
    limit: String,
    page: String,
    /// `lastSeenAt`, `messageCount` or `guildJoinedAt`.
    sort_by: String,
    sort_order: String,
    /// `on_server` (without a value), `left` or `all`.
    server_status: Option<String>,
    /// `human` (without a value), `bot` or `all`.
    bot_filter: Option<String>,
}

impl Asked {
    /// The members the search is about, among those of a server.
    fn matching(&self) -> Condition {
        let mut matching = Condition::all();
        let text = self.q.trim();
        if !text.is_empty() {
            matching = matching.add(
                Condition::any()
                    .add(Column::Username.ilike(like_pattern("%", text, "%")))
                    .add(Column::DisplayName.ilike(like_pattern("%", text, "%")))
                    .add(Column::UserId.like(like_pattern("", text, "%"))),
            );
        }
        matching = match self.server_status.as_deref() {
            None | Some("on_server") => matching.add(Column::GuildLeftAt.is_null()),
            Some("left") => matching.add(Column::GuildLeftAt.is_not_null()),
            Some(_) => matching,
        };
        match self.bot_filter.as_deref() {
            Some("all") => matching,
            Some("bot") => matching.add(Column::IsBot.eq(true)),
            _ => matching.add(Column::IsBot.eq(false)),
        }
    }

    fn order(&self) -> (Column, Order) {
        let column = match self.sort_by.as_str() {
            "messageCount" => Column::MessageCount,
            "guildJoinedAt" => Column::GuildJoinedAt,
            _ => Column::LastSeenAt,
        };
        let order = if self.sort_order == "asc" {
            Order::Asc
        } else {
            Order::Desc
        };
        (column, order)
    }
}

/// A whole number of an address, from 1 to `most`; `usual` for nothing, zero
/// or anything else than a number.
fn whole(sent: &str, usual: f64, most: f64) -> u64 {
    let number = sent.trim().parse::<f64>().unwrap_or(usual).trunc();
    let number = if number == 0.0 || number.is_nan() {
        usual
    } else {
        number
    };
    number.clamp(1.0, most) as u64
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let rights = Sections::of(db, &member, MEMBERS).await?.rights(MEMBERS);
    if !member.access.can_manage_settings() && !rights.can_view {
        return Err(sections::closed(MEMBERS));
    }

    let size = whole(&asked.limit, USUAL_PAGE, LONGEST_PAGE);
    let page = whole(&asked.page, 1.0, LAST_PAGE);
    let data_id = data_server(db, &member.guild_id).await;
    let (rows, counts) = tokio::try_join!(
        one_page(db, &data_id, &asked, (page - 1) * size, size),
        counted(db, &data_id, &asked),
    )?;
    let mut members = listed_with_directory(&engine, &member.guild_id, &data_id, rows).await;
    let text = asked.q.trim();
    if members.is_empty() && !text.is_empty() && asked.server_status.as_deref() != Some("left") {
        members = found_on_discord(&engine, &member.guild_id, &data_id, text, size).await;
    }
    let listed = i64::try_from(members.len()).unwrap_or(0);
    // Discord's own count when the server was just read, bots included.
    let on_server = server::kept_server(&member.guild_id)
        .and_then(|server| server.as_ref().as_ref()?.member_count)
        .unwrap_or(counts.on_server);
    Ok(Json(json!({
        "members": members,
        "totalFound": Ord::max(counts.found, listed),
        "totalPages": u64::try_from(counts.found).unwrap_or(0).div_ceil(size),
        "onServerCount": on_server,
        "leftCount": counts.left,
        "botCount": counts.bots,
    }))
    .into_response())
}

/// Who Discord finds on the server under the name `text`; nobody when it
/// doesn't answer in time.
async fn found_on_discord(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    text: &str,
    most: u64,
) -> Vec<Value> {
    let search = server::search_members(guild_id, text, most);
    let Ok(Ok(found)) = tokio::time::timeout(LONGEST_WAIT, search).await else {
        return Vec::new();
    };
    let user_ids: Vec<&str> = found.iter().map(Member::id).collect();
    let (refusals, presences) = tokio::join!(
        not_followed(&engine.db, data_id, &user_ids),
        member_directory::presences(engine, guild_id, &user_ids),
    );
    found
        .iter()
        .map(|member| {
            let presence = presences
                .get(member.id())
                .copied()
                .filter(|_| !refusals.contains(member.id()));
            just_met(guild_id, member, presence)
        })
        .collect()
}

/// Those of `user_ids` who refuse that their presence is followed: everyone
/// when it can't be read, rather than betraying a refusal.
async fn not_followed(db: &ADb, data_id: &str, user_ids: &[&str]) -> HashSet<String> {
    let refusals = Entity::find()
        .select_only()
        .column(Column::UserId)
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.is_in(user_ids.iter().copied()))
        .filter(Column::PresenceTrackingOptOut.eq(true))
        .into_tuple::<String>()
        .all(db)
        .await;
    match refusals {
        Ok(refusals) => refusals.into_iter().collect(),
        Err(error) => {
            tracing::warn!(%error, "refus de suivi de présence illisibles");
            user_ids.iter().map(|id| (*id).to_string()).collect()
        }
    }
}

/// A member the database has never seen.
fn just_met(guild_id: &str, member: &Member, presence: Option<PresenceStatus>) -> Value {
    let joined = member.joined_at.as_deref().and_then(date_in);
    json!({
        "presenceStatus": presence,
        "id": member.id(),
        "displayName": member.shown_name(),
        "username": member.user.username,
        "isNamed": true,
        "avatarUrl": avatar_of(guild_id, member, AVATAR_SIZE),
        "isBot": member.user.bot,
        "lastSeenAt": null,
        "messageCount": 0,
        "guildJoinedAt": joined.as_ref().map(iso_date),
        "guildLeftAt": null,
        "isOnServer": true,
    })
}

/// The columns read, in the order `shown` takes them.
type Row = (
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

async fn one_page(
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
async fn listed_with_directory(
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
            shown(row, identity, presence)
        })
        .collect()
}

fn is_written(name: Option<&String>) -> bool {
    name.is_some_and(|name| !name.is_empty())
}

/// The counters above the list.
struct Counts {
    found: i64,
    on_server: i64,
    left: i64,
    bots: i64,
}

/// The four counters in one reading of the server's members.
async fn counted(db: &ADb, data_id: &str, asked: &Asked) -> Result<Counts, DbErr> {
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
fn shown(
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
