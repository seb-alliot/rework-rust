//! `GET /detections` and `GET /detections/{user_id}`: the members suspected, and the
//! whole evidence against one of them.
use runique::chrono::TimeDelta;
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use super::{Evidence, Place, Suspect, ages::said_age, evidence_of, signals::Signal};
use crate::double_accounts::{Doing, MemberInPath, enter};
use base_cache::member_directory;
use base_discord::server_content::server::{self, Member};
use base_discord_people::{
    identities::{avatar_of, once_each, resized},
    presence_status::PresenceStatus,
};
use base_web::response::Failure;
use base_writing::{format::IsoDate, sent_values::date_in};
use entities_servers::member_profile::{Column, Entity};
use guild_core::{access::Own, language, network::data_server};

const MOST_LISTED: u64 = 200;
/// The other accounts shown for each.
const MOST_ALTS: usize = 5;
const PICTURE: u16 = 256;
const SMALL_PICTURE: u16 = 64;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Listed<'a> {
    id: &'a str,
    username: Option<&'a str>,
    display_name: Option<&'a str>,
    avatar_url: Option<String>,
    is_bot: bool,
    account_created_at: Option<IsoDate>,
    guild_joined_at: Option<IsoDate>,
    guild_left_at: Option<IsoDate>,
    last_seen_at: IsoDate,
    message_count: i32,
    is_on_server: bool,
    presence_status: Option<PresenceStatus>,
    account_age_ms: Option<i64>,
    account_age_label: String,
    #[serde(flatten)]
    held: Held<'a>,
}

/// What is held against a member.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Held<'a> {
    suspected_alts: Vec<Alt<'a>>,
    evidence: Option<ShownEvidence<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownEvidence<'a> {
    reasons: &'a [Signal],
    total_score: i64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Alt<'a> {
    user_id: &'a str,
    username: Option<String>,
    avatar_url: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, guild_id).await;
    let place = Place {
        guild_id,
        data_id: &data_id,
        lang: language::spoken_on(db, guild_id).await,
    };
    let suspects = search!(Entity =>
        GuildId eq data_id.as_str(), IsSuspectedDc eq true, desc LastSeenAt, desc GuildJoinedAt)
    .into_select()
    .limit(MOST_LISTED)
    .into_partial_model::<Suspect>()
    .all(db)
    .await?;
    let user_ids: Vec<&str> = suspects.iter().map(|who| who.user_id.as_str()).collect();
    let members = async { Ok::<_, Failure>(server::all_members(guild_id).await?) };
    let evidence = async { Ok::<_, Failure>(evidence_of(db, place, &suspects, false).await?) };
    let presences =
        async { Ok::<_, Failure>(member_directory::presences(&engine, guild_id, &user_ids).await) };
    let (members, evidence, presences) = tokio::try_join!(members, evidence, presences)?;

    let wanted: HashSet<&str> = user_ids.iter().copied().collect();
    let present: HashMap<&str, &Member> = members
        .iter()
        .filter(|member| wanted.contains(member.id()))
        .map(|member| (member.id(), member))
        .collect();
    let alts = alts_in(&engine, place, evidence.iter().flatten()).await?;
    let detections: Vec<Listed> = suspects
        .iter()
        .zip(&evidence)
        .map(|(who, evidence)| {
            let id = who.user_id.as_str();
            let member = present.get(id).copied();
            let presence = match member {
                None => Some(PresenceStatus::Left),
                // They refused to have it followed.
                Some(_) if who.presence_tracking_opt_out => None,
                Some(_) => presences.get(id).copied(),
            };
            listed(place, who, member, presence, held(evidence.as_ref(), &alts))
        })
        .collect();
    let answer = json!({ "total": detections.len(), "detections": detections });
    Ok(Json(answer).into_response())
}

pub async fn read_one(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
) -> Result<Response, Failure> {
    let (db, guild_id) = (&engine.db, member.guild_id.as_str());
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, guild_id).await;
    let place = Place {
        guild_id,
        data_id: &data_id,
        lang: language::spoken_on(db, guild_id).await,
    };
    let suspect = search!(Entity => GuildId eq data_id.as_str(), UserId eq user_id.as_str())
        .into_select()
        .into_partial_model::<Suspect>()
        .all(db)
        .await?;
    let evidence = evidence_of(db, place, &suspect, true).await?;
    let Some(evidence) = evidence.into_iter().flatten().next() else {
        return Err(Failure::refused(
            StatusCode::NOT_FOUND,
            &t("api.detection_none"),
        ));
    };
    let alts = alts_in(&engine, place, std::iter::once(&evidence)).await?;
    Ok(Json(held(Some(&evidence), &alts)).into_response())
}

fn listed<'a>(
    place: Place<'_>,
    who: &'a Suspect,
    member: Option<&Member>,
    presence_status: Option<PresenceStatus>,
    held: Held<'a>,
) -> Listed<'a> {
    let joined_at = member
        .and_then(|member| member.joined_at.as_deref())
        .and_then(date_in)
        .or(who.guild_joined_at);
    let age = joined_at
        .zip(who.account_created_at)
        .map(|(joined, created)| (joined - created).max(TimeDelta::zero()));
    let picture = member.and_then(|member| avatar_of(place.guild_id, member, PICTURE));
    let shown_name = who.display_name.as_ref().or(who.user_tag.as_ref());
    Listed {
        id: &who.user_id,
        username: who.username.as_deref(),
        display_name: shown_name.or(who.username.as_ref()).map(String::as_str),
        avatar_url: picture.or_else(|| who.avatar_url.clone()),
        is_bot: who.is_bot,
        account_created_at: who.account_created_at.map(IsoDate),
        guild_joined_at: joined_at.map(IsoDate),
        guild_left_at: who.guild_left_at.map(IsoDate),
        last_seen_at: IsoDate(who.last_seen_at),
        message_count: who.message_count,
        is_on_server: member.is_some(),
        presence_status,
        account_age_ms: age.map(|age| age.num_milliseconds()),
        account_age_label: age.map_or_else(
            || t("api.detection_age_unknown").into_owned(),
            |age| said_age(place.lang, age),
        ),
        held,
    }
}

fn held<'a>(evidence: Option<&'a Evidence>, alts: &HashMap<&'a str, Alt<'a>>) -> Held<'a> {
    let named = evidence.into_iter().flat_map(shown_alts);
    Held {
        suspected_alts: named.filter_map(|alt| alts.get(alt).cloned()).collect(),
        evidence: evidence.map(|evidence| ShownEvidence {
            reasons: &evidence.signals,
            total_score: evidence.total,
        }),
    }
}

fn shown_alts(evidence: &Evidence) -> impl Iterator<Item = &str> {
    evidence.alts.iter().take(MOST_ALTS).map(String::as_str)
}

/// The accounts named by `all`, as the server knows them.
async fn alts_in<'a>(
    engine: &AEngine,
    place: Place<'_>,
    all: impl Iterator<Item = &'a Evidence>,
) -> Result<HashMap<&'a str, Alt<'a>>, Failure> {
    let user_ids = once_each(all.flat_map(shown_alts));
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let profiles = search!(Entity =>
        GuildId eq place.data_id, UserId in (user_ids))
    .into_select()
    .select_only()
    .columns([Column::UserId, Column::Username, Column::AvatarUrl])
    .into_tuple::<(String, Option<String>, Option<String>)>()
    .all(&engine.db);
    let seen = async {
        Ok::<_, DbErr>(member_directory::members(engine, place.guild_id, &user_ids).await)
    };
    let (profiles, seen) = tokio::try_join!(profiles, seen)?;
    let mut profiles: HashMap<String, (Option<String>, Option<String>)> = profiles
        .into_iter()
        .map(|(id, username, picture)| (id, (username, picture)))
        .collect();
    let alts = user_ids.into_iter().map(|user_id| {
        let (username, picture) = profiles.remove(user_id).unwrap_or_default();
        let seen = seen.get(user_id);
        let seen_picture = || Some(resized(seen?.avatar_url.clone()?, SMALL_PICTURE));
        let alt = Alt {
            user_id,
            username: username.or_else(|| seen.map(|seen| seen.username.clone())),
            avatar_url: picture.or_else(seen_picture),
        };
        (user_id, alt)
    });
    Ok(alts.collect())
}
