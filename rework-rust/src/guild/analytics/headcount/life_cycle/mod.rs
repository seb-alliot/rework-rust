//! `GET /analytics/audience/lifecycle`: how many members are new, regular,
//! fading or silent at the end of the period, against the end of the one
//! before, and who to go and talk to.
mod segments;

use runique::chrono::{NaiveTime, TimeDelta};
use runique::sea_orm::DerivePartialModel;
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    AVATAR_SIZE, Asked, enter_paid_analysis, kept_if, kept_or_read,
    reading::{
        periods::{Range, key},
        scope::Scope,
    },
};
use base_discord_people::identities::{resized, tag_badge};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};
use segments::{Counts, Segment, Windows, windows_at};

const KEPT_SECONDS: u64 = 600;
const MOST_LISTED: usize = 100;
const TRANSITIONS_SHOWN: usize = 12;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownLifeCycle {
    pub as_of: String,
    pub prev_as_of: String,
    pub channel_ignored: bool,
    pub counts: Counts,
    pub prev_counts: Counts,
    pub transitions: Vec<Transition>,
    pub lists: Lists,
}

/// How many members went from one stage to another.
#[derive(Serialize)]
pub struct Transition {
    pub from: Segment,
    pub to: Segment,
    pub count: usize,
}

#[derive(Serialize)]
pub struct Lists {
    pub declining: Vec<ListedMember>,
    pub dormant: Vec<ListedMember>,
    pub reactivated: Vec<ListedMember>,
    pub new: Vec<ListedMember>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedMember {
    pub user_id: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub last_active: Option<String>,
    pub recent_days: i64,
    pub previous_days: i64,
    pub joined_at: Option<String>,
    pub server_tag: Option<ShownTag>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownTag {
    pub tag: String,
    pub badge_url: Option<String>,
}

type Joined = (String, Option<NaiveDateTime>);

/// `GET /analytics/audience/lifecycle`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    let cache_key = format!(
        "guild:{guild_id}:analytics:audience:lifecycle:{}",
        scope.cache_key(&range)
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let members = search!(profile::Entity =>
            GuildId eq data_id.as_str(), IsBot eq false, GuildLeftAt isnull)
        .into_select()
        .filter(scope.of_members(Expr::col(profile::Column::UserId)))
        .select_only()
        .columns([profile::Column::UserId, profile::Column::GuildJoinedAt])
        .into_tuple::<Joined>()
        .all(db);
        let (members, now, before) = tokio::try_join!(
            members,
            windows_at(db, guild_id, range.end, &scope),
            windows_at(db, guild_id, range.previous_end, &scope),
        )?;

        let (end, previous_end) = (last_second(range.end), last_second(range.previous_end));
        let days_ago = |end: NaiveDateTime, joined_at: &Option<NaiveDateTime>| {
            joined_at.map(|joined_at| (end - joined_at).num_seconds().div_euclid(86_400))
        };
        let (mut counts, mut previous_counts) = (Counts::default(), Counts::default());
        let mut moves: Vec<Transition> = Vec::new();
        let mut listed: HashMap<Segment, Vec<&Joined>> = HashMap::new();
        for member in &members {
            let (user_id, joined_at) = member;
            let segment = Segment::of(now.get(user_id), days_ago(end, joined_at));
            counts.add(segment);
            listed.entry(segment).or_default().push(member);
            // Who came since then had no stage at the time.
            if joined_at.is_some_and(|joined_at| joined_at > previous_end) {
                continue;
            }
            let from = Segment::of(before.get(user_id), days_ago(previous_end, joined_at));
            previous_counts.add(from);
            if from == segment {
                continue;
            }
            match moves
                .iter_mut()
                .find(|known| known.from == from && known.to == segment)
            {
                Some(known) => known.count += 1,
                None => moves.push(Transition {
                    from,
                    to: segment,
                    count: 1,
                }),
            }
        }
        moves.sort_by_key(|transition| std::cmp::Reverse(transition.count));
        moves.truncate(TRANSITIONS_SHOWN);

        let mut first = |segment: Segment| {
            let mut members = listed.remove(&segment).unwrap_or_default();
            if segment == Segment::New {
                members.sort_by_key(|(_, joined_at)| std::cmp::Reverse(*joined_at));
            } else {
                // Those who were there the most are to be written to first.
                members.sort_by_key(|(user_id, _)| {
                    let days = now.get(user_id).map_or(0, |windows| windows.previous_28);
                    std::cmp::Reverse(days)
                });
            }
            members.truncate(MOST_LISTED);
            members
        };
        let declining = first(Segment::Declining);
        let dormant = first(Segment::Dormant);
        let reactivated = first(Segment::Reactivated);
        let new = first(Segment::New);
        let ids: Vec<&str> = [&declining, &dormant, &reactivated, &new]
            .into_iter()
            .flatten()
            .map(|(user_id, _)| user_id.as_str())
            .collect();
        let mut faces = faces_of(db, &data_id, &ids).await?;
        let mut shown = |members: Vec<&Joined>| -> Vec<ListedMember> {
            members
                .into_iter()
                .map(|member| listed_member(member, now.get(&member.0), &mut faces))
                .collect()
        };
        let lists = Lists {
            declining: shown(declining),
            dormant: shown(dormant),
            reactivated: shown(reactivated),
            new: shown(new),
        };
        kept_if(
            &ShownLifeCycle {
                as_of: key(range.end),
                prev_as_of: key(range.previous_end),
                channel_ignored: scope.is_by_channel(),
                counts,
                prev_counts: previous_counts,
                transitions: moves,
                lists,
            },
            scope.is_certain,
        )
    })
    .await
}

fn last_second(day: NaiveDate) -> NaiveDateTime {
    day.and_time(NaiveTime::MIN) + TimeDelta::seconds(86_399)
}

/// The name, the picture and the tag of a member.
type Face = (Option<String>, Option<String>, Option<ShownTag>);

async fn faces_of(
    db: &ADb,
    data_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, Face>, DbErr> {
    #[derive(DerivePartialModel)]
    #[sea_orm(entity = "profile::Entity")]
    struct Row {
        user_id: String,
        display_name: Option<String>,
        global_name: Option<String>,
        username: Option<String>,
        avatar_url: Option<String>,
        primary_guild_id: Option<String>,
        primary_guild_tag: Option<String>,
        primary_guild_badge: Option<String>,
    }
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows = search!(profile::Entity => GuildId eq data_id, UserId in (user_ids))
        .into_select()
        .into_partial_model::<Row>()
        .all(db)
        .await?;
    let faces = rows.into_iter().map(|row| {
        let name = row.display_name.or(row.global_name).or(row.username);
        let picture = row.avatar_url.map(|address| resized(address, AVATAR_SIZE));
        let tag = row.primary_guild_id.zip(row.primary_guild_tag);
        let tag = tag.map(|(server_id, tag)| ShownTag {
            tag,
            badge_url: row
                .primary_guild_badge
                .map(|badge| tag_badge(&server_id, &badge)),
        });
        (row.user_id, (name, picture, tag))
    });
    Ok(faces.collect())
}

fn listed_member(
    (user_id, joined_at): &Joined,
    windows: Option<&Windows>,
    faces: &mut HashMap<String, Face>,
) -> ListedMember {
    // Each member is in one list only.
    let (name, avatar_url, server_tag) = faces.remove(user_id).unwrap_or_default();
    ListedMember {
        user_id: user_id.clone(),
        name,
        avatar_url,
        last_active: windows.map(|windows| windows.last_day.clone()),
        recent_days: windows.map_or(0, |windows| windows.last_28),
        previous_days: windows.map_or(0, |windows| windows.previous_28),
        joined_at: joined_at.as_ref().map(iso_date),
        server_tag,
    }
}
