//! `GET /api/dashboard/guilds/{guild_id}/members/search`: the list of the
//! members, from the database. The directory the bot keeps in Redis tells who
//! is online and names those the database doesn't. A member neither names
//! comes with `isNamed: false`: the page asks `/members/identities` who they
//! are once the list is shown, instead of making everyone wait for Discord.
//! Discord is only asked for a name the database doesn't know at all.
mod listed_members;
mod moderation_marks;

use std::time::Duration;

use chrono::TimeDelta;
use runique::{db::sql_dialect::like_pattern, prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use crate::member_file::member_profile::MEMBERS;
use base_cache::member_directory;
use base_database::db::now;
use base_discord::server_content::server::{self, Member};
use base_discord_people::{identities::avatar_of, presence_status::PresenceStatus};
use base_web::response::Failure;
use base_writing::{
    format::{IsoDate, is_discord_id},
    sent_values::date_in,
};
use entities_servers::member_profile::{Column, Entity};
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    network::data_server,
};
use listed_members::{ListedMember, counted, listed_with_directory, one_page};
use sea_query::{Expr, Order, extension::postgres::PgExpr};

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
    /// The id of a role, or `none` for who has none.
    role: String,
    joined_within_days: String,
    inactive_days: String,
}

/// The oldest a filter of days goes back to: ten years.
const MOST_DAYS: i64 = 3650;

/// When it was, `sent` days ago; `None` for anything else than a number of days.
fn days_ago(sent: &str) -> Option<NaiveDateTime> {
    let days = sent.parse::<i64>().ok()?;
    (1..=MOST_DAYS)
        .contains(&days)
        .then(|| now() - TimeDelta::days(days))
}

impl Asked {
    /// The members the search is about, among those of a server.
    fn matching(&self) -> Condition {
        let mut matching = Condition::all();
        let text = self.q.trim();
        if !text.is_empty() {
            let holding = like_pattern("%", text, "%");
            matching = matching.add(
                Condition::any()
                    .add(Column::Username.ilike(holding.clone()))
                    .add(Column::DisplayName.ilike(holding))
                    .add(Column::UserId.like(like_pattern("", text, "%"))),
            );
        }
        matching = match self.server_status.as_deref() {
            None | Some("on_server") => matching.add(Column::GuildLeftAt.is_null()),
            Some("left") => matching.add(Column::GuildLeftAt.is_not_null()),
            Some(_) => matching,
        };
        if self.role == "none" {
            matching = matching.add(Column::RolesSnapshot.eq(Vec::<String>::new()));
        } else if is_discord_id(&self.role) {
            let carried = Expr::col(Column::RolesSnapshot).contains(vec![self.role.clone()]);
            matching = matching.add(carried);
        }
        if let Some(oldest) = days_ago(&self.joined_within_days) {
            matching = matching.add(Column::GuildJoinedAt.gte(oldest));
        }
        if let Some(latest) = days_ago(&self.inactive_days) {
            matching = matching.add(Column::LastSeenAt.lt(latest));
        }
        match self.bot_filter.as_deref() {
            Some("all") => matching,
            Some("bot") => matching.add(Column::IsBot.eq(true)),
            _ => matching.add(Column::IsBot.eq(false)),
        }
    }

    /// Whether it asks for what Discord's own search can't tell.
    fn is_beyond_discord(&self) -> bool {
        self.role == "none"
            || is_discord_id(&self.role)
            || days_ago(&self.joined_within_days).is_some()
            || days_ago(&self.inactive_days).is_some()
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
fn whole_number_up_to(sent: &str, usual: f64, most: f64) -> u64 {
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

    let size = whole_number_up_to(&asked.limit, USUAL_PAGE, LONGEST_PAGE);
    let page = whole_number_up_to(&asked.page, 1.0, LAST_PAGE);
    let data_id = data_server(db, &member.guild_id).await;
    let (rows, counts) = tokio::try_join!(
        one_page(db, &data_id, &asked, (page - 1) * size, size),
        counted(db, &data_id, &asked),
    )?;
    let mut members = listed_with_directory(&engine, &member.guild_id, &data_id, rows).await;
    let text = asked.q.trim();
    let asks_discord = !text.is_empty()
        && asked.server_status.as_deref() != Some("left")
        && !asked.is_beyond_discord();
    if members.is_empty() && asks_discord {
        members = found_on_discord(&engine, &member.guild_id, &data_id, text, size).await;
    }
    moderation_marks::add_to(db, &data_id, &mut members).await;
    let listed = i64::try_from(members.len()).unwrap_or(0);
    // Discord's own count when the server was just read, bots included.
    let on_server = server::kept_server(&member.guild_id)
        .and_then(|server| server.as_ref().as_ref()?.member_count)
        .unwrap_or(counts.on_server);
    Ok(Json(Answer {
        members,
        total_found: Ord::max(counts.found, listed),
        total_pages: u64::try_from(counts.found).unwrap_or(0).div_ceil(size),
        on_server_count: on_server,
        left_count: counts.left,
        bot_count: counts.bots,
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    members: Vec<ListedMember>,
    total_found: i64,
    total_pages: u64,
    on_server_count: i64,
    left_count: i64,
    bot_count: i64,
}

/// Who Discord finds on the server under the name `text`; nobody when it
/// doesn't answer in time.
async fn found_on_discord(
    engine: &AEngine,
    guild_id: &str,
    data_id: &str,
    text: &str,
    most: u64,
) -> Vec<ListedMember> {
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
            unknown_member(guild_id, member, presence)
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
fn unknown_member(
    guild_id: &str,
    member: &Member,
    presence: Option<PresenceStatus>,
) -> ListedMember {
    let joined = member.joined_at.as_deref().and_then(date_in);
    ListedMember {
        presence_status: presence,
        id: member.id().to_string(),
        display_name: member.shown_name().to_string(),
        username: member.user.username.clone(),
        is_named: true,
        avatar_url: avatar_of(guild_id, member, AVATAR_SIZE),
        is_bot: member.user.bot,
        last_seen_at: None,
        message_count: 0,
        guild_joined_at: joined.map(IsoDate),
        guild_left_at: None,
        is_on_server: true,
        moderation: None,
    }
}
