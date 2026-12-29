//! `/api/user/*`, as the bot answers them.
use runique::sea_orm::Condition;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    access,
    guilds::{self, Guild, Guilds},
};
use base_auth::{session::Session, signed_in::SignedIn};
use base_discord::DiscordError;
use base_settings::SETTINGS;
use base_web::{
    custom_domain::is_closed_here,
    response::{Failure, missing_settings_response},
};
use base_writing::format::name_sort_key;
use entities_team::staff_server_link;

/// Administrator, which covers all the bot needs.
const INVITE_PERMISSIONS: &str = "8";

/// `/api/user/me`
pub async fn read_own_account(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    let is_bot_admin = access::is_bot_admin(&engine.db, &session.user_id).await?;
    Ok(Json(OwnAccount {
        id: &session.user_id,
        username: &session.username,
        avatar: session.avatar.as_deref(),
        is_bot_admin,
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct OwnAccount<'a> {
    id: &'a str,
    username: &'a str,
    avatar: Option<&'a str>,
    is_bot_admin: bool,
}

#[derive(Serialize)]
struct OpenGuilds<'a> {
    guilds: Vec<OpenGuild<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenGuild<'a> {
    pub id: &'a str,
    pub name: &'a str,
    pub icon: Option<&'a str>,
    owner: bool,
    bot_present: bool,
    pub access_level: &'static str,
    pub is_staff_server: bool,
    pub paired_guild_id: Option<String>,
    pub billing_access: bool,
}

/// `?refresh=1` asks Discord again at once.
#[derive(Deserialize)]
pub struct RefreshQuery {
    refresh: Option<String>,
}

impl RefreshQuery {
    fn is_asked(&self) -> bool {
        matches!(self.refresh.as_deref(), Some("1" | "true"))
    }
}

/// `/api/user/guilds`: the servers with the bot whose dashboard the member may
/// open.
pub async fn guilds(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Query(asked): Query<RefreshQuery>,
) -> Result<Response, Failure> {
    let missing = SETTINGS.missing_for_servers();
    if !missing.is_empty() {
        return Ok(missing_settings_response(&missing));
    }
    let reachable = Reachable::ask(&engine.db, &session, asked.is_asked()).await?;
    let guilds = reachable.open_guilds(&engine.db, &session).await?;
    Ok(Json(OpenGuilds { guilds }).into_response())
}

/// What tells which dashboards a member may open.
pub struct Reachable {
    is_bot_admin: bool,
    present: Guilds,
    mine: Option<Guilds>,
}

impl Reachable {
    pub async fn ask(db: &ADb, session: &Session, refresh: bool) -> Result<Self, Failure> {
        let (is_bot_admin, present, mine) = tokio::join!(
            access::is_bot_admin(db, &session.user_id),
            guilds::of_bot(),
            member_guilds(session, refresh),
        );
        let (is_bot_admin, present) = (is_bot_admin?, present?);
        // Every server is open to a bot administrator, with or without their list.
        if mine.is_none() && !is_bot_admin {
            let cause = "serveurs du membre inconnus".to_string();
            return Err(DiscordError::Unavailable(cause).into());
        }
        Ok(Self {
            is_bot_admin,
            present,
            mine,
        })
    }

    /// The servers with the bot whose dashboard the member may open, by name.
    pub async fn open_guilds(
        &self,
        db: &ADb,
        session: &Session,
    ) -> Result<Vec<OpenGuild<'_>>, DbErr> {
        open_guilds(
            db,
            session,
            self.is_bot_admin,
            &self.present,
            self.mine.as_ref(),
        )
        .await
    }
}

/// Borrowed from the bot's servers, `present`.
async fn open_guilds<'a>(
    db: &ADb,
    session: &Session,
    is_bot_admin: bool,
    present: &'a [Guild],
    mine: Option<&Guilds>,
) -> Result<Vec<OpenGuild<'a>>, DbErr> {
    let mine: HashMap<&str, &Guild> = mine
        .into_iter()
        .flat_map(|guilds| guilds.iter())
        .map(|guild| (guild.id.as_str(), guild))
        .collect();
    let is_admin = |id: &str| is_bot_admin || mine.get(id).copied().is_some_and(Guild::is_admin);

    let candidates: Vec<&'a Guild> = present
        .iter()
        .filter(|guild| is_bot_admin || mine.contains_key(guild.id.as_str()))
        .filter(|guild| !is_closed_here(&guild.id, is_bot_admin))
        .collect();
    let ids: Vec<&str> = candidates.iter().map(|guild| guild.id.as_str()).collect();
    let mut rules = access::rules(db, &ids).await?;
    let new: Vec<&str> = ids
        .iter()
        .copied()
        .filter(|id| !rules.contains_key(*id))
        .collect();
    if !new.is_empty() {
        access::record(db, &new).await?;
        rules.extend(
            new.into_iter()
                .map(|id| (id.to_string(), access::Rules::default())),
        );
    }
    let others: Vec<&str> = ids.iter().copied().filter(|id| !is_admin(id)).collect();

    let mut links = search!(staff_server_link::Entity => Enabled eq true)
        .into_select()
        .select_only()
        .columns([
            staff_server_link::Column::MainGuildId,
            staff_server_link::Column::StaffGuildId,
        ]);
    // A bot administrator opens every server: all the links are theirs.
    if !is_bot_admin {
        links = links.filter(
            Condition::any()
                .add(staff_server_link::Column::MainGuildId.is_in(ids.iter().copied()))
                .add(staff_server_link::Column::StaffGuildId.is_in(ids.iter().copied())),
        );
    }
    let (opened, links) = tokio::try_join!(
        access::opened_to(db, &session.user_id, &others, &rules),
        links.into_tuple::<(String, String)>().all(db),
    )?;
    let main_of: HashMap<&str, &str> = links
        .iter()
        .map(|(main, staff)| (staff.as_str(), main.as_str()))
        .collect();
    let staff_of: HashMap<&str, &str> = links
        .iter()
        .map(|(main, staff)| (main.as_str(), staff.as_str()))
        .collect();

    let mut guilds: Vec<OpenGuild> = candidates
        .into_iter()
        .filter(|guild| is_admin(&guild.id) || opened.contains(&guild.id))
        .map(|guild| {
            let id = guild.id.as_str();
            let is_admin = is_admin(id);
            OpenGuild {
                id,
                name: &guild.name,
                icon: guild.icon.as_deref(),
                // `guild` is the bot's view: its `owner` is about the bot.
                owner: mine.get(id).is_some_and(|guild| guild.owner),
                bot_present: true,
                access_level: if is_admin { "admin" } else { "moderator" },
                is_staff_server: main_of.contains_key(id),
                paired_guild_id: main_of
                    .get(id)
                    .or_else(|| staff_of.get(id))
                    .map(ToString::to_string),
                billing_access: rules.get(id).map_or(is_admin, |rules| {
                    rules.opens_billing(&session.user_id, is_admin)
                }),
            }
        })
        .collect();
    guilds.sort_by_cached_key(|guild| name_sort_key(guild.name));
    Ok(guilds)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManagedGuild<'a> {
    id: &'a str,
    name: &'a str,
    icon: Option<&'a str>,
    owner: bool,
    bot_present: bool,
}

/// `/api/user/servers`: the servers the member administers, those without the
/// bot first, to add it.
pub async fn servers(
    SignedIn(session): SignedIn,
    Query(asked): Query<RefreshQuery>,
) -> Result<Response, Failure> {
    let missing = SETTINGS.missing_for_servers();
    if !missing.is_empty() {
        return Ok(missing_settings_response(&missing));
    }
    let (present, mine) = tokio::join!(guilds::of_bot(), member_guilds(&session, asked.is_asked()));
    let Some(mine) = mine else {
        return Ok(managed(&[], true));
    };
    let present = present?;
    let present: HashSet<&str> = present.iter().map(|guild| guild.id.as_str()).collect();
    let mut guilds: Vec<ManagedGuild> = mine
        .iter()
        .filter(|guild| guild.owner || guild.is_admin())
        .map(|guild| ManagedGuild {
            id: &guild.id,
            name: &guild.name,
            icon: guild.icon.as_deref(),
            owner: guild.owner,
            bot_present: present.contains(guild.id.as_str()),
        })
        .collect();
    guilds.sort_by_cached_key(|guild| (guild.bot_present, name_sort_key(guild.name)));
    Ok(managed(&guilds, false))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ManagedGuilds<'a> {
    guilds: &'a [ManagedGuild<'a>],
    client_id: &'static str,
    invite_permissions: &'static str,
    oauth_unavailable: bool,
}

fn managed(guilds: &[ManagedGuild], oauth_unavailable: bool) -> Response {
    Json(ManagedGuilds {
        guilds,
        client_id: &SETTINGS.discord_client_id,
        invite_permissions: INVITE_PERMISSIONS,
        oauth_unavailable,
    })
    .into_response()
}

/// The member's servers; `None` when Discord doesn't give them.
async fn member_guilds(session: &Session, refresh: bool) -> Option<Guilds> {
    let token = session.access_token()?;
    guilds::of_member(&session.user_id, &token, refresh)
        .await
        .ok()
}
