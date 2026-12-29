//! `GET /analytics/interactions`: the graph of who answers, mentions and reacts
//! to whom. The answers and the mentions come from the counts of each pair, or
//! from the journal for a server that has none yet; the reactions are only in
//! the journal.
mod in_journal;

use std::{cmp::Reverse, collections::BTreeMap};

use runique::chrono::Utc;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    Asked, enter_paid_analysis, kept_or_read,
    reading::periods::{day_at_head, days_asked, key, moved, start_of_day},
    to_keep,
};
use base_cache::member_directory;
use base_discord_people::presence_status::PresenceStatus;
use base_web::response::Failure;
use entities_measures::member_interaction_daily_stat as interaction;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};
use in_journal::{REACTION_ADDED, read_in_journal};

const KEPT_SECONDS: u64 = 60;
/// Past it the graph can't be read, and laying it out freezes the browser.
const MEMBERS_SHOWN: usize = 300;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGraph {
    pub nodes: Vec<Node>,
    pub edges: Vec<ShownLink>,
    pub hidden_members_count: usize,
    pub total_active_members: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    pub id: String,
    pub label: String,
    pub avatar: Option<String>,
    pub activity_count: i64,
    pub status: PresenceStatus,
}

#[derive(Serialize)]
pub struct ShownLink {
    pub from: String,
    pub to: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub count: i64,
}

#[derive(Clone, Copy)]
enum Kind {
    Mention,
    Reply,
    Reaction,
}

const KINDS: [&str; 3] = ["mention", "reply", "reaction"];

/// What two members exchanged, kept under the direction met first.
struct Link {
    from: String,
    to: String,
    counts: [i64; KINDS.len()],
}

#[derive(Default)]
struct Links {
    pairs: BTreeMap<(String, String), Link>,
    activity: HashMap<String, i64>,
}

impl Links {
    fn add(&mut self, from: &str, to: &str, kind: Kind, count: i64) {
        // Nobody is linked to themselves.
        if from == to || count <= 0 {
            return;
        }
        let pair = if from < to { (from, to) } else { (to, from) };
        let link = self
            .pairs
            .entry((pair.0.to_string(), pair.1.to_string()))
            .or_insert_with(|| Link {
                from: from.to_string(),
                to: to.to_string(),
                counts: [0; KINDS.len()],
            });
        link.counts[kind as usize] += count;
        for member in [from, to] {
            *self.activity.entry(member.to_string()).or_default() += count;
        }
    }
}

/// `GET /analytics/interactions?period=&startDate=&endDate=`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let days = days_asked(&asked, "period", 30, 1, 366);
    let day = |name: &str| asked.get(name).and_then(|sent| day_at_head(sent));
    let end = day("endDate").unwrap_or_else(|| Utc::now().date_naive());
    let start = day("startDate").unwrap_or_else(|| moved(end, -days));
    let cache_key = format!(
        "guild:{guild_id}:analytics:interactions:{days}:{}:{}",
        key(start),
        key(end)
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let mut links = Links::default();
        let counted = search!(interaction::Entity =>
            GuildId eq guild_id, DateKey gte key(start), DateKey lte key(end))
        .into_select()
        .select_only()
        .columns([
            interaction::Column::UserId,
            interaction::Column::TargetUserId,
        ])
        .expr(interaction::Column::Replies.sum())
        .expr(interaction::Column::Mentions.sum())
        .group_by(interaction::Column::UserId)
        .group_by(interaction::Column::TargetUserId)
        .into_tuple::<(String, String, Option<i64>, Option<i64>)>()
        .all(db)
        .await?;
        // Counted there, the answers would count twice if read in the journal too.
        let only = (!counted.is_empty()).then_some(REACTION_ADDED);
        for (from, to, replies, mentions) in counted {
            links.add(&from, &to, Kind::Reply, replies.unwrap_or(0));
            links.add(&from, &to, Kind::Mention, mentions.unwrap_or(0));
        }
        let within = (start_of_day(start), start_of_day(moved(end, 1)));
        read_in_journal(db, guild_id, within, only, &mut links).await?;
        to_keep(&drawn(&engine, guild_id, links).await?)
    })
    .await
}

/// The most active members, and the links between them.
async fn drawn(engine: &AEngine, guild_id: &str, links: Links) -> Result<ShownGraph, DbErr> {
    let total_active_members = links.activity.len();
    let mut ranked: Vec<(String, i64)> = links.activity.into_iter().collect();
    ranked.sort_unstable_by(|a, b| (Reverse(a.1), &a.0).cmp(&(Reverse(b.1), &b.0)));
    // Read twice as wide, the bots being taken out after.
    ranked.truncate(MEMBERS_SHOWN * 2);
    let ids: Vec<&str> = ranked.iter().map(|(id, _)| id.as_str()).collect();
    let mut known = profiles_of(&engine.db, guild_id, &ids).await?;
    let presences = member_directory::presences(engine, guild_id, &ids).await;

    let read = ranked.len();
    ranked.retain(|(id, _)| known.get(id).is_none_or(|known| !known.is_bot));
    let bots = read - ranked.len();
    ranked.truncate(MEMBERS_SHOWN);
    let shown: HashSet<&str> = ranked.iter().map(|(id, _)| id.as_str()).collect();
    let edges = links
        .pairs
        .into_values()
        .filter(|link| shown.contains(link.from.as_str()) && shown.contains(link.to.as_str()))
        .flat_map(|link| {
            KINDS
                .into_iter()
                .zip(link.counts)
                .filter(|(_, count)| *count > 0)
                .map(|(kind, count)| ShownLink {
                    from: link.from.clone(),
                    to: link.to.clone(),
                    kind,
                    count,
                })
                .collect::<Vec<_>>()
        })
        .collect();
    let hidden_members_count = total_active_members.saturating_sub(bots + ranked.len());
    let nodes = ranked
        .into_iter()
        .map(|(id, activity_count)| {
            let known = known.remove(&id);
            // Who refused to be followed is shown offline.
            let hides_status = known.as_ref().is_some_and(|known| known.hides_status);
            let status = presences
                .get(&id)
                .copied()
                .filter(|_| !hides_status)
                .unwrap_or(PresenceStatus::Offline);
            let (label, avatar) = known.map_or((None, None), |known| (known.name, known.avatar));
            Node {
                label: label.unwrap_or_else(|| format!("User {id}")),
                avatar,
                activity_count,
                status,
                id,
            }
        })
        .collect();
    Ok(ShownGraph {
        nodes,
        edges,
        hidden_members_count,
        total_active_members,
    })
}

struct Known {
    name: Option<String>,
    avatar: Option<String>,
    is_bot: bool,
    hides_status: bool,
}

async fn profiles_of(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, Known>, DbErr> {
    type Row = (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        bool,
        bool,
    );
    let rows: Vec<Row> = search!(profile::Entity =>
        GuildId eq data_server(db, guild_id).await, UserId in (user_ids))
    .into_select()
    .select_only()
    .columns([
        profile::Column::UserId,
        profile::Column::DisplayName,
        profile::Column::GlobalName,
        profile::Column::Username,
        profile::Column::AvatarUrl,
        profile::Column::IsBot,
        profile::Column::PresenceTrackingOptOut,
    ])
    .into_tuple()
    .all(db)
    .await?;
    let first_written = |names: [Option<String>; 3]| {
        names
            .into_iter()
            .flatten()
            .find(|name| !name.trim().is_empty())
    };
    Ok(rows
        .into_iter()
        .map(
            |(id, shown, global, account, avatar, is_bot, hides_status)| {
                let known = Known {
                    name: first_written([shown, global, account]),
                    avatar,
                    is_bot,
                    hides_status,
                };
                (id, known)
            },
        )
        .collect())
}
