//! `GET /analytics/categories/{category_id}`: a category of channels, what
//! happens in it and who is there the most.
mod answers;

pub use answers::{
    BusiestMember, ListedCurve, ShownCategorySheet, ShownCategorySheetCategorySheetKpis,
    ShownCategorySheetCategorySheetKpisMessageShare, ShownCategorySheetCategorySheetKpisMessages,
    ShownCategorySheetCategorySheetKpisVoiceMinutes, ShownCategorySheetCategorySheetSeries,
    VoiceDayOfCategory,
};
use std::collections::BTreeMap;

use runique::{prelude::*, translation::t, utils::aliases::ADb};

use super::channel_tree::{Activity, Days, Tree, channels_inside};
use crate::{
    Asked, discord_server, enter_paid_analysis, identities_still_there, kept_or_read,
    reading::periods::{Range, each_day, key},
    rounded, share, to_keep,
};
use base_discord::server_content::server::kind;
use base_discord_people::present_members::usual_picture;
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use entities_measures::{
    channel_daily_stat as by_channel, guild_daily_stat as whole,
    message_content_daily_stat as written,
};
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

/// The messages and the voice of the `channels`, by day.
async fn by_day(
    db: &ADb,
    guild_id: &str,
    channels: &[&str],
    (start, end): Days,
) -> Result<HashMap<String, Activity>, DbErr> {
    let days: Vec<(String, i64, i64)> = by_channel::Entity::find()
        .select_only()
        .column(by_channel::Column::DateKey)
        .column_as(by_channel::Column::MessagesCount.sum(), "messages")
        .column_as(by_channel::Column::VoiceMinutes.sum(), "minutes")
        .filter(by_channel::Column::GuildId.eq(guild_id))
        .filter(by_channel::Column::DateKey.gte(start))
        .filter(by_channel::Column::DateKey.lte(end))
        .filter(by_channel::Column::ChannelId.is_in(channels.iter().copied()))
        .group_by(by_channel::Column::DateKey)
        .into_tuple()
        .all(db)
        .await?;
    let days = days.into_iter().map(|(day, messages, voice_minutes)| {
        let activity = Activity {
            messages,
            voice_minutes,
        };
        (day, activity)
    });
    Ok(days.collect())
}

/// The messages and the voice of the whole server.
async fn of_server(db: &ADb, guild_id: &str, (start, end): Days) -> Result<Activity, DbErr> {
    let sums: Option<(Option<i64>, Option<i64>)> = whole::Entity::find()
        .select_only()
        .column_as(whole::Column::MessagesCount.sum(), "messages")
        .column_as(whole::Column::VoiceMinutes.sum(), "minutes")
        .filter(whole::Column::GuildId.eq(guild_id))
        .filter(whole::Column::DateKey.gte(start))
        .filter(whole::Column::DateKey.lte(end))
        .into_tuple()
        .one(db)
        .await?;
    let (messages, voice_minutes) = sums.unwrap_or_default();
    Ok(Activity {
        messages: messages.unwrap_or(0),
        voice_minutes: voice_minutes.unwrap_or(0),
    })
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
        let threads = threads.filter(|thread| {
            let parent = thread.parent_id();
            parent.is_some_and(|parent| channels.contains(&parent))
        });
        let mut with_threads = channels.clone();
        with_threads.extend(threads.map(|thread| thread.id.as_str()));

        let data_id = data_server(db, guild_id).await;
        let (from, over) = range.instants();
        let messages = written::Entity::find()
            .select_only()
            .columns([written::Column::DateKey, written::Column::UserId])
            .column_as(written::Column::Messages.sum(), "messages")
            .filter(written::Column::GuildId.eq(guild_id))
            .filter(written::Column::DateKey.gte(start.as_str()))
            .filter(written::Column::DateKey.lte(end.as_str()))
            .filter(written::Column::ChannelId.is_in(channels.iter().copied()))
            .filter(written::Column::Messages.gt(0))
            .group_by(written::Column::DateKey)
            .group_by(written::Column::UserId)
            .into_tuple::<(String, String, i64)>()
            .all(db);
        let sessions = session::Entity::find()
            .select_only()
            .columns([
                session::Column::UserId,
                session::Column::JoinedAt,
                session::Column::LeftAt,
            ])
            .filter(session::Column::GuildId.eq(data_id))
            .filter(session::Column::ChannelId.is_in(with_threads.iter().copied()))
            .filter(session::Column::JoinedAt.gte(from))
            .filter(session::Column::JoinedAt.lt(over))
            .limit(MOST_SESSIONS)
            .into_tuple::<(String, NaiveDateTime, Option<NaiveDateTime>)>()
            .all(db);
        let (tree, messages, sessions, server_now, server_before, now, before) = tokio::try_join!(
            Tree::read(db, guild_id, server, &range),
            messages,
            sessions,
            of_server(db, guild_id, range.keys()),
            of_server(db, guild_id, range.previous_keys()),
            by_day(db, guild_id, &with_threads, range.keys()),
            by_day(db, guild_id, &with_threads, range.previous_keys()),
        )?;

        // Who wrote and who spoke, by day, then over the whole period.
        let mut writers: HashMap<&str, HashSet<&str>> = HashMap::new();
        let mut members: BTreeMap<&str, Activity> = BTreeMap::new();
        for (day, user_id, messages) in &messages {
            writers.entry(day).or_default().insert(user_id);
            members.entry(user_id).or_default().messages += messages;
        }
        let mut speakers: HashMap<String, HashSet<&str>> = HashMap::new();
        for (user_id, joined_at, left_at) in &sessions {
            let day = key(joined_at.date());
            speakers.entry(day).or_default().insert(user_id);
            let minutes = left_at.map_or(0.0, |left_at| {
                let stayed = (left_at - *joined_at).num_milliseconds();
                rounded(stayed as f64 / 60_000.0).max(0.0)
            });
            members.entry(user_id).or_default().voice_minutes += minutes as i64;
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
        let ids: Vec<&str> = members.iter().map(|(id, _)| *id).collect();
        let who = identities_still_there(db, guild_id, &ids).await?;
        let members: Vec<_> = members
            .into_iter()
            .map(|(id, activity)| {
                let known = who.get(id);
                let picture = known.map(|known| {
                    let chosen = known.avatar_url.clone();
                    chosen.unwrap_or_else(|| usual_picture(id))
                });
                BusiestMember {
                    user_id: id,
                    name: known.map(|known| known.name.as_str()),
                    avatar_url: picture,
                    messages: activity.messages,
                    voice_minutes: activity.voice_minutes,
                }
            })
            .collect();

        let mut branches = tree.branches.into_iter();
        let branch = branches.find(|branch| branch.id.as_ref() == Some(&category_id));
        let (inside_now, inside_before, channels) = branch
            .map(|branch| (branch.now, branch.before, branch.channels))
            .unwrap_or_default();
        let share = |part: i64, whole: i64| share(part, whole).unwrap_or(0.0);
        to_keep(&ShownCategorySheet {
            range: range.shown(),
            id: category_id,
            name: &category.name,
            kpis: ShownCategorySheetCategorySheetKpis {
                messages: ShownCategorySheetCategorySheetKpisMessages {
                    value: inside_now.messages,
                    previous: inside_before.messages,
                },
                voice_minutes: ShownCategorySheetCategorySheetKpisVoiceMinutes {
                    value: inside_now.voice_minutes,
                    previous: inside_before.voice_minutes,
                },
                active_members: active,
                message_share: ShownCategorySheetCategorySheetKpisMessageShare {
                    value: share(inside_now.messages, server_now.messages),
                    previous: share(inside_before.messages, server_before.messages),
                },
                voice_share: share(inside_now.voice_minutes, server_now.voice_minutes),
            },
            daily,
            series: ShownCategorySheetCategorySheetSeries {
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
