//! `GET /analytics/categories/{category_id}`: a category of channels, what
//! happens in it and who is there the most.
mod answers;
mod counted;

pub use answers::{
    BusiestMember, CategoryCurves, CategoryFigures, Compared, ListedCurve, ShownCategorySheet,
    VoiceDayOfCategory,
};
use std::collections::BTreeMap;

use runique::sea_orm::QueryTrait;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use counted::{by_day, minutes_by_day, of_server};

use super::channel_tree::{Activity, Days, Tree, channels_inside};
use crate::{
    Asked,
    activity::counters::rows,
    discord_server, enter_paid_analysis, identities_still_there, kept_or_read,
    reading::periods::{Range, each_day, key},
    share, to_keep,
};
use base_discord::server_content::server::kind;
use base_discord_people::present_members::usual_picture;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_measures::message_content_daily_stat as written;
use entities_protection::dc_voice_session as session;
use guild_core::{access::InGuild, network::data_server};

const KEPT_SECONDS: u64 = 300;
const MOST_SESSIONS: u64 = 50_000;
const SHOWN_MEMBERS: usize = 8;
/// How long the voice sessions are kept.
const VOICE_DAYS: u32 = 60;

#[derive(Deserialize)]
pub struct CategoryInPath {
    category_id: String,
}

fn not_found() -> Failure {
    Failure::refused(StatusCode::NOT_FOUND, &t("api.category_not_found"))
}

fn curve(days: &HashMap<String, Activity>, start: NaiveDate, end: NaiveDate) -> Vec<ListedCurve> {
    each_day(start, end)
        .into_iter()
        .map(|day| {
            let day = key(day);
            let activity = days.get(&day).copied().unwrap_or_default();
            ListedCurve {
                date_key: day,
                messages: activity.messages,
                voice_minutes: activity.voice_minutes,
            }
        })
        .collect()
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(CategoryInPath { category_id }): Path<CategoryInPath>,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    if !is_discord_id(&category_id) {
        let why = t("api.category_id_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let (start, end) = range.keys();
    let cache_key = format!("guild:{guild_id}:analytics:category:{category_id}:{start}:{end}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let (server, _) = discord_server(guild_id).await;
        let server = (*server).as_ref().ok_or_else(not_found)?;
        let category = server
            .channel(&category_id)
            .filter(|channel| channel.kind == kind::CATEGORY)
            .ok_or_else(not_found)?;
        let channels: Vec<&str> = channels_inside(server, Some(&category_id))
            .into_iter()
            .map(|channel| channel.id.as_str())
            .collect();
        // An open thread counts for its channel.
        let threads = server.channels.iter().filter(|channel| channel.is_thread());
        let inside: HashSet<&str> = channels.iter().copied().collect();
        let threads = threads.filter(|thread| {
            let parent = thread.parent_id();
            parent.is_some_and(|parent| inside.contains(parent))
        });
        let mut with_threads = channels.clone();
        with_threads.extend(threads.map(|thread| thread.id.as_str()));

        let data_id = data_server(db, guild_id).await;
        let messages = messages_by_member(db, guild_id, &channels, range.keys());
        let sessions = voice_by_member(db, &data_id, &with_threads, &range);
        let (tree, messages, sessions, server_now, server_before, now, before) = tokio::try_join!(
            Tree::read(db, guild_id, server, &range),
            messages,
            sessions,
            of_server(db, guild_id, range.keys()),
            of_server(db, guild_id, range.previous_keys()),
            by_day(db, guild_id, &with_threads, range.keys()),
            by_day(db, guild_id, &with_threads, range.previous_keys()),
        )?;

        let (daily, active, members) = presence(&messages, &sessions, &range);
        let members = busiest(db, guild_id, members).await?;

        let mut branches = tree.branches.into_iter();
        let branch = branches.find(|branch| branch.id == Some(category_id.as_str()));
        let (inside_now, inside_before, channels) = branch
            .map(|branch| (branch.now, branch.before, branch.channels))
            .unwrap_or_default();
        let share = |part: i64, whole: i64| share(part, whole).unwrap_or(0.0);
        to_keep(&ShownCategorySheet {
            range: range.shown(),
            id: category_id,
            name: &category.name,
            kpis: CategoryFigures {
                messages: Compared {
                    value: inside_now.messages,
                    previous: inside_before.messages,
                },
                voice_minutes: Compared {
                    value: inside_now.voice_minutes,
                    previous: inside_before.voice_minutes,
                },
                active_members: active,
                message_share: Compared {
                    value: share(inside_now.messages, server_now.messages),
                    previous: share(inside_before.messages, server_before.messages),
                },
                voice_share: share(inside_now.voice_minutes, server_now.voice_minutes),
            },
            daily,
            series: CategoryCurves {
                current: curve(&now, range.start, range.end),
                previous: curve(&before, range.previous_start, range.previous_end),
            },
            voice_history_days: VOICE_DAYS,
            channels,
            top_members: members,
        })
    })
    .await
}

/// The messages of each member in the `channels`, by day.
async fn messages_by_member(
    db: &ADb,
    guild_id: &str,
    channels: &[&str],
    (start, end): Days,
) -> Result<Vec<(String, String, i64)>, DbErr> {
    written::Entity::find()
        .select_only()
        .columns([written::Column::DateKey, written::Column::UserId])
        .column_as(written::Column::Messages.sum(), "messages")
        .filter(written::Column::GuildId.eq(guild_id))
        .filter(written::Column::DateKey.gte(start))
        .filter(written::Column::DateKey.lte(end))
        .filter(written::Column::ChannelId.is_in(channels.iter().copied()))
        .filter(written::Column::Messages.gt(0))
        .group_by(written::Column::DateKey)
        .group_by(written::Column::UserId)
        .into_tuple::<(String, String, i64)>()
        .all(db)
        .await
}

/// The minutes each member spoke in the `channels`, by day.
async fn voice_by_member(
    db: &ADb,
    data_id: &str,
    channels: &[&str],
    range: &Range,
) -> Result<Vec<(String, NaiveDate, i64)>, DbErr> {
    let (from, over) = range.instants();
    let heard = session::Entity::find()
        .select_only()
        .columns([
            session::Column::UserId,
            session::Column::JoinedAt,
            session::Column::LeftAt,
        ])
        .filter(session::Column::GuildId.eq(data_id))
        .filter(session::Column::ChannelId.is_in(channels.iter().copied()))
        .filter(session::Column::JoinedAt.gte(from))
        .filter(session::Column::JoinedAt.lt(over))
        .limit(MOST_SESSIONS)
        .into_query();
    rows(db, &minutes_by_day(heard)).await
}

/// Who wrote and who spoke, day by day, how many did over the whole period,
/// then those who did the most.
fn presence<'a>(
    messages: &'a [(String, String, i64)],
    sessions: &'a [(String, NaiveDate, i64)],
    range: &Range,
) -> (Vec<VoiceDayOfCategory>, usize, Vec<(&'a str, Activity)>) {
    let mut writers: HashMap<&str, HashSet<&str>> = HashMap::new();
    let mut members: BTreeMap<&str, Activity> = BTreeMap::new();
    for (day, user_id, messages) in messages {
        writers.entry(day).or_default().insert(user_id);
        members.entry(user_id).or_default().messages += messages;
    }
    let mut speakers: HashMap<String, HashSet<&str>> = HashMap::new();
    for (user_id, day, minutes) in sessions {
        speakers.entry(key(*day)).or_default().insert(user_id);
        members.entry(user_id).or_default().voice_minutes += minutes;
    }
    let active = members.len();
    let nobody = HashSet::new();
    let daily: Vec<_> = each_day(range.start, range.end)
        .into_iter()
        .map(|day| {
            let day = key(day);
            let wrote = writers.get(day.as_str()).unwrap_or(&nobody);
            let spoke = speakers.get(&day).unwrap_or(&nobody);
            let both = wrote.intersection(spoke).count();
            VoiceDayOfCategory {
                date_key: day,
                text_only: wrote.len() - both,
                voice_only: spoke.len() - both,
                both,
            }
        })
        .collect();

    let mut members: Vec<(&str, Activity)> = members.into_iter().collect();
    // Ten minutes of voice weigh as much as a message.
    members.sort_by_key(|(_, activity)| {
        std::cmp::Reverse(activity.messages * 10 + activity.voice_minutes)
    });
    members.truncate(SHOWN_MEMBERS);
    (daily, active, members)
}

/// The same members with their names and their pictures.
async fn busiest(
    db: &ADb,
    guild_id: &str,
    members: Vec<(&str, Activity)>,
) -> Result<Vec<BusiestMember>, DbErr> {
    let ids: Vec<&str> = members.iter().map(|(id, _)| *id).collect();
    let mut who = identities_still_there(db, guild_id, &ids).await?;
    Ok(members
        .into_iter()
        .map(|(id, activity)| {
            let (name, avatar_url) = who
                .remove(id)
                .map(|known| {
                    let picture = known.avatar_url.unwrap_or_else(|| usual_picture(id));
                    (known.name, picture)
                })
                .unzip();
            BusiestMember {
                user_id: id.to_string(),
                name,
                avatar_url,
                messages: activity.messages,
                voice_minutes: activity.voice_minutes,
            }
        })
        .collect())
}
