//! `/api/public/profile/{user_id}`: what a member shows of themselves to
//! anyone. A member has one profile for each server: the one that changed last
//! is shown. A private one keeps its figures for its owner and for who opens
//! the dashboard of its server.
mod changes;
mod opened;
pub mod roles;

use runique::{prelude::*, translation::t};

use crate::access;
use base_auth::signed_in::SignedIn;
use base_database::db::now;
use base_discord::server_content::server::{self, User};
use base_discord_people::identities::{account_avatar, usual_avatar};
use base_web::response::Failure;
use base_writing::{
    format::{IsoDate, created_at_of_id, is_discord_id},
    sent_values::Filled,
};
use entities_community_life::{event, event_participant as participant};
use entities_measures::member_invite as invite;
use entities_servers::member_profile::{self as profile, Model};
use roles::{NamedRole, ShownRole, main_role, roles_of};

pub use changes::{save, save_own};

const AVATAR: u16 = 256;
const MOST_EVENTS: u64 = 12;

#[derive(Deserialize)]
pub struct MemberInPath {
    user_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PublicProfile<'a> {
    user_id: &'a str,
    username: Option<&'a str>,
    global_name: Option<&'a str>,
    display_name: Option<&'a str>,
    avatar: Option<&'a str>,
    banner: Option<&'a str>,
    bio: Option<&'a str>,
    is_private: bool,
    roles: Vec<ShownRole<'a>>,
    primary_role: Option<ShownRole<'a>>,
    account_created_at: Option<IsoDate>,
    guild_joined_at: Option<IsoDate>,
    guild_left_at: Option<IsoDate>,
    last_seen_at: Option<IsoDate>,
    message_count: Option<i32>,
    voice_time_seconds: Option<i32>,
    invite: Option<ShownInvite<'a>>,
    event_participations: Vec<Participation<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownInvite<'a> {
    invite_code: Option<&'a str>,
    inviter_id: Option<&'a str>,
    inviter_tag: Option<&'a str>,
    joined_at: IsoDate,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Participation<'a> {
    id: &'a str,
    event_id: &'a str,
    title: &'a str,
    #[serde(rename = "type")]
    kind: &'static str,
    date: IsoDate,
    score: i32,
}

/// `GET /api/public/profile/{user_id}`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Path(MemberInPath { user_id }): Path<MemberInPath>,
    signed_in: Result<SignedIn, Response>,
) -> Result<Response, Failure> {
    let viewer = signed_in.ok().map(|SignedIn(session)| session);
    let viewer = viewer.as_ref().map(|session| session.user_id.as_str());
    read_as(&engine, viewer, &user_id).await
}

/// The same for a page read by `viewer`, `None` for who isn't signed in.
pub async fn read_as(
    engine: &AEngine,
    viewer: Option<&str>,
    user_id: &str,
) -> Result<Response, Failure> {
    check_id(user_id)?;
    let db = &engine.db;
    let Some(kept) = last_profile(db, user_id).await? else {
        return of_account(user_id).await;
    };
    let roles = roles_shown(&kept).await;
    let is_open = !kept.is_profile_private || is_let_in(db, viewer, &kept).await;
    let (came_by, played) = if is_open {
        tokio::try_join!(last_invite(db, &kept), last_events(db, &kept, MOST_EVENTS))?
    } else {
        (None, Vec::new())
    };
    let mut shown = PublicProfile::of(&kept, &roles);
    if is_open {
        shown.bio = kept.bio.as_deref();
        shown.is_private = kept.is_profile_private;
        shown.account_created_at = kept.account_created_at.map(IsoDate);
        shown.guild_joined_at = kept.guild_joined_at.map(IsoDate);
        shown.last_seen_at = Some(IsoDate(kept.last_seen_at));
        shown.message_count = Some(kept.message_count);
        shown.voice_time_seconds = Some(kept.voice_time_seconds);
        shown.invite = came_by.as_ref().map(ShownInvite::from);
        shown.event_participations = played.iter().map(Participation::from).collect();
    }
    Ok(Json(shown).into_response())
}

fn check_id(user_id: &str) -> Result<(), Failure> {
    if is_discord_id(user_id) {
        return Ok(());
    }
    let why = t("api.member_identifier_invalid");
    Err(Failure::wrong_saying(&why))
}

/// The profile of the member that changed last, on whichever server.
async fn last_profile(db: &ADb, user_id: &str) -> Result<Option<Model>, DbErr> {
    search!(profile::Entity => UserId eq user_id, desc UpdatedAt)
        .first(db)
        .await
}

/// Whether `viewer` reads a private profile.
async fn is_let_in(db: &ADb, viewer: Option<&str>, kept: &Model) -> bool {
    let Some(viewer) = viewer else {
        return false;
    };
    if viewer == kept.user_id {
        return true;
    }
    match access::resolve(db, &kept.guild_id, viewer).await {
        Ok(access) => access.is_some(),
        // Not known: the profile stays private.
        Err(failure) => {
            let status = failure.into_response().status();
            tracing::warn!(%status, guild_id = kept.guild_id, "accès illisible pour un profil privé");
            false
        }
    }
}

/// The profile is worth showing without them.
async fn roles_shown(kept: &Model) -> Vec<NamedRole> {
    let snapshot = kept.roles_snapshot.as_deref().unwrap_or_default();
    match server::server(&kept.guild_id).await {
        Ok(server) => (*server)
            .as_ref()
            .map(|server| roles_of(server, snapshot))
            .unwrap_or_default(),
        Err(error) => {
            tracing::warn!(%error, "profil public sans ses rôles");
            Vec::new()
        }
    }
}

/// How the member last came on the server.
pub async fn last_invite(db: &ADb, kept: &Model) -> Result<Option<invite::Model>, DbErr> {
    let (guild_id, user_id) = (kept.guild_id.as_str(), kept.user_id.as_str());
    search!(invite::Entity => GuildId eq guild_id, UserId eq user_id, desc JoinedAt)
        .first(db)
        .await
}

pub type Played = (participant::Model, event::Model);

/// The last events of the server the member took part in, `most` of them, the latest
/// first.
pub async fn last_events(db: &ADb, kept: &Model, most: u64) -> Result<Vec<Played>, DbErr> {
    let (guild_id, user_id) = (kept.guild_id.as_str(), kept.user_id.as_str());
    let played = search!(participant::Entity =>
        GuildId eq guild_id, UserId eq user_id, desc CreatedAt)
    .limit(most)
    .all(db)
    .await?;
    if played.is_empty() {
        return Ok(Vec::new());
    }
    let ids: Vec<&str> = played
        .iter()
        .map(|played| played.event_id.as_str())
        .collect();
    let events = search!(event::Entity => Id in (ids)).all(db).await?;
    let mut events: HashMap<String, event::Model> = events
        .into_iter()
        .map(|event| (event.id.clone(), event))
        .collect();
    // One part for each event: none is taken twice.
    Ok(played
        .into_iter()
        .filter_map(|played| {
            let event = events.remove(&played.event_id)?;
            Some((played, event))
        })
        .collect())
}

/// Someone no server knows yet: their account alone.
async fn of_account(user_id: &str) -> Result<Response, Failure> {
    let account = server::ask_user(user_id)
        .await
        .inspect_err(|error| tracing::warn!(%error, user_id, "compte Discord illisible"))
        .ok()
        .flatten();
    let Some(account) = account else {
        let why = t("api.public_profile_unknown");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let avatar = avatar_of(&account);
    let shown_name = account.global_name.as_deref().unwrap_or(&account.username);
    let shown = PublicProfile {
        user_id: &account.id,
        username: Some(&account.username),
        global_name: account.global_name.as_deref(),
        display_name: Some(shown_name),
        avatar: Some(&avatar),
        banner: None,
        bio: None,
        is_private: false,
        roles: Vec::new(),
        primary_role: None,
        account_created_at: created_at_of_id(user_id).map(IsoDate),
        guild_joined_at: None,
        guild_left_at: None,
        last_seen_at: Some(IsoDate(now())),
        message_count: Some(0),
        voice_time_seconds: Some(0),
        invite: None,
        event_participations: Vec::new(),
    };
    Ok(Json(shown).into_response())
}

fn avatar_of(account: &User) -> String {
    account_avatar(account, AVATAR).unwrap_or_else(|| usual_avatar(&account.id))
}

impl<'a> PublicProfile<'a> {
    /// What a private profile shows: a name, a picture and roles.
    fn of(kept: &'a Model, roles: &'a [NamedRole]) -> Self {
        let written = |text: &'a Option<String>| text.filled();
        let account_name = || written(&kept.global_name).or(kept.username.as_deref());
        Self {
            user_id: &kept.user_id,
            username: kept.username.as_deref(),
            global_name: kept.global_name.as_deref(),
            display_name: written(&kept.display_name).or_else(account_name),
            avatar: kept.avatar_url.as_deref(),
            banner: kept.banner_url.as_deref(),
            bio: None,
            is_private: true,
            roles: roles.iter().map(ShownRole::from).collect(),
            primary_role: main_role(roles).map(ShownRole::from),
            account_created_at: None,
            guild_joined_at: None,
            guild_left_at: kept.guild_left_at.map(IsoDate),
            last_seen_at: None,
            message_count: None,
            voice_time_seconds: None,
            invite: None,
            event_participations: Vec::new(),
        }
    }
}

impl<'a> From<&'a invite::Model> for ShownInvite<'a> {
    fn from(invite: &'a invite::Model) -> Self {
        Self {
            invite_code: invite.invite_code.as_deref(),
            inviter_id: invite.inviter_id.as_deref(),
            inviter_tag: invite.inviter_tag.as_deref(),
            joined_at: IsoDate(invite.joined_at),
        }
    }
}

impl<'a> From<&'a Played> for Participation<'a> {
    fn from((played, event): &'a Played) -> Self {
        Self {
            id: &played.id,
            event_id: &played.event_id,
            title: &event.title,
            kind: event.kind.db_value(),
            date: IsoDate(played.created_at),
            score: played.score,
        }
    }
}
