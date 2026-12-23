//! `GET /api/dashboard/guilds/{guild_id}/members/identities?ids=`: the name,
//! the picture, the server tag and the boost of the members a page shows. The
//! database answers for most of them, then the directory the bot keeps in
//! Redis; Discord is asked for those neither names, and their name is then
//! written in the database: the search needs it.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, tokio::task::JoinSet, utils::aliases::ADb};

use super::member_profile::MEMBERS;
use crate::{
    cache::{
        member_directory::{self, DirectoryMember, ServerTag},
        unknown_accounts,
    },
    common::{background::run_in_background, db::now, format::iso_date, response::Failure},
    discord::{
        DiscordError,
        identities::{account_avatar, avatar_of, most_asked, tag_badge},
        server::{self, User},
    },
    entities::member_profile::{ActiveModel, Column, Entity},
    guild::{access::InGuild, features::sections::Sections, network::data_server},
};

const MOST_IDENTITIES: usize = 100;
const IMAGE_SIZE: u16 = 256;
/// A slow answer of Discord doesn't hold the page back.
const LONGEST_WAIT: Duration = Duration::from_secs(5);

#[derive(Deserialize)]
pub struct Wanted {
    #[serde(default)]
    ids: String,
}

/// Who a member is, as every page shows them.
pub(super) struct Identity {
    pub username: String,
    pub display_name: String,
    pub avatar_url: Option<String>,
    server_tag: Option<ServerTag>,
    boosting_since: Option<String>,
}

impl Identity {
    /// Who the bot last saw.
    pub fn met(member: &DirectoryMember) -> Self {
        Self {
            username: member.username.clone(),
            display_name: member.shown_name().to_string(),
            avatar_url: member.avatar_url.clone(),
            server_tag: member.server_tag.clone(),
            boosting_since: member.boosting_since.clone(),
        }
    }
}

/// What Discord says of an identifier.
enum Asked {
    Found(Identity),
    /// No such account.
    Unknown,
    /// Discord didn't answer: it will be asked again.
    Unanswered,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(wanted): Query<Wanted>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::of(db, &member, MEMBERS).await?;
    let mut user_ids: Vec<&str> = Vec::new();
    for id in wanted.ids.split(',') {
        let has_the_form =
            (15..=21).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
        if has_the_form && user_ids.len() < MOST_IDENTITIES && !user_ids.contains(&id) {
            user_ids.push(id);
        }
    }

    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let (identities, directory) = tokio::join!(
        named_in_database(db, &data_id, &user_ids),
        member_directory::members(&engine, guild_id, &user_ids),
    );
    let mut identities = identities?;
    // The tag and the boost change without the database being told at once.
    for (user_id, identity) in &mut identities {
        if let Some(live) = directory.get(user_id).filter(|member| member.on_server) {
            if live.server_tag.is_some() {
                identity.server_tag.clone_from(&live.server_tag);
            }
            identity.boosting_since.clone_from(&live.boosting_since);
        }
    }

    let mut found = HashMap::new();
    let mut nameless = Vec::new();
    for user_id in user_ids {
        if identities.contains_key(user_id) {
            continue;
        }
        match directory.get(user_id) {
            Some(member) => {
                found.insert(user_id.to_string(), Identity::met(member));
            }
            None => nameless.push(user_id),
        }
    }
    found.extend(ask_discord(&engine, guild_id, &nameless).await);
    keep_names(&engine, data_id, &found);
    identities.extend(found);

    let identities: HashMap<String, Value> = identities
        .into_iter()
        .map(|(user_id, identity)| (user_id, shown(identity)))
        .collect();
    Ok(Json(json!({ "identities": identities })).into_response())
}

async fn named_in_database(
    db: &ADb,
    data_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, Identity>, DbErr> {
    type Row = (
        String,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<String>,
        Option<NaiveDateTime>,
    );
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let rows: Vec<Row> = Entity::find()
        .select_only()
        .columns([
            Column::UserId,
            Column::Username,
            Column::DisplayName,
            Column::GlobalName,
            Column::AvatarUrl,
            Column::PrimaryGuildId,
            Column::PrimaryGuildTag,
            Column::PrimaryGuildBadge,
            Column::BoostingSince,
        ])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.is_in(user_ids.iter().copied()))
        .into_tuple()
        .all(db)
        .await?;

    let mut identities = HashMap::new();
    for (user_id, username, shown_name, account_name, avatar_url, tag_of, tag, badge, boosting) in
        rows
    {
        // A line made from the identifier alone has no name: Discord gives it.
        let name = [shown_name, account_name, username.clone()]
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty());
        let Some(display_name) = name else {
            continue;
        };
        let server_tag = match (tag_of.as_deref(), tag.as_deref()) {
            (Some(tag_of), Some(tag)) if !tag_of.is_empty() && !tag.is_empty() => {
                Some(shown_tag(tag_of, tag, badge.as_deref()))
            }
            _ => None,
        };
        let identity = Identity {
            username: username.unwrap_or_else(|| display_name.clone()),
            display_name,
            avatar_url,
            server_tag,
            boosting_since: boosting.as_ref().map(iso_date),
        };
        identities.insert(user_id, identity);
    }
    Ok(identities)
}

/// Who `user_ids` are according to Discord, asked about a few of them at a
/// time and never about those it is known not to have.
async fn ask_discord(
    engine: &AEngine,
    guild_id: &str,
    user_ids: &[&str],
) -> HashMap<String, Identity> {
    let unknown = unknown_accounts::among(engine, user_ids).await;
    let mut answers = JoinSet::new();
    let to_ask = user_ids.iter().filter(|id| !unknown.contains(**id));
    for user_id in to_ask.take(most_asked()) {
        let (guild_id, user_id) = (guild_id.to_string(), (*user_id).to_string());
        answers.spawn(async move {
            let asked = tokio::time::timeout(LONGEST_WAIT, ask_one(&guild_id, &user_id)).await;
            let answer = match asked {
                Ok(Ok(answer)) => answer,
                Ok(Err(error)) => {
                    tracing::warn!(%error, %user_id, "membre sans nom : Discord ne répond pas");
                    Asked::Unanswered
                }
                Err(_) => Asked::Unanswered,
            };
            (user_id, answer)
        });
    }

    let mut identities = HashMap::new();
    while let Some(answer) = answers.join_next().await {
        match answer {
            Ok((user_id, Asked::Found(identity))) => {
                identities.insert(user_id, identity);
            }
            Ok((user_id, Asked::Unknown)) => unknown_accounts::remember(engine, &user_id).await,
            Ok((_, Asked::Unanswered)) | Err(_) => {}
        }
    }
    identities
}

async fn ask_one(guild_id: &str, user_id: &str) -> Result<Asked, DiscordError> {
    let member = server::member(guild_id, user_id).await?;
    if let Some(member) = (*member).as_ref() {
        return Ok(Asked::Found(Identity {
            username: member.user.username.clone(),
            display_name: member.shown_name().to_string(),
            avatar_url: avatar_of(guild_id, member, IMAGE_SIZE),
            server_tag: live_tag(&member.user),
            boosting_since: member.premium_since.as_deref().map(as_iso_date),
        }));
    }
    // Someone who left: only their account can still name them.
    let Some(account) = server::ask_user(user_id).await? else {
        return Ok(Asked::Unknown);
    };
    let name = account.global_name.as_ref().unwrap_or(&account.username);
    Ok(Asked::Found(Identity {
        display_name: name.clone(),
        avatar_url: account_avatar(&account, IMAGE_SIZE),
        server_tag: live_tag(&account),
        boosting_since: None,
        username: account.username,
    }))
}

/// A date of Discord, written as those of the database.
fn as_iso_date(date: &str) -> String {
    DateTime::parse_from_rfc3339(date)
        .map_or_else(|_| date.to_string(), |date| iso_date(&date.naive_utc()))
}

fn live_tag(account: &User) -> Option<ServerTag> {
    let (guild_id, tag, badge) = account.server_tag()?;
    Some(shown_tag(guild_id, tag, badge))
}

fn shown_tag(guild_id: &str, tag: &str, badge: Option<&str>) -> ServerTag {
    let badge = badge.filter(|badge| !badge.is_empty());
    ServerTag {
        guild_id: guild_id.to_string(),
        tag: tag.to_string(),
        badge_url: badge.map(|badge| tag_badge(guild_id, badge)),
    }
}

fn shown(identity: Identity) -> Value {
    json!({
        "username": identity.username,
        "displayName": identity.display_name,
        "avatarUrl": identity.avatar_url,
        "serverTag": identity.server_tag,
        "boostingSince": identity.boosting_since,
    })
}

/// Writes the names just found aside: the answer doesn't wait for it.
pub(super) fn keep_names(engine: &AEngine, data_id: String, found: &HashMap<String, Identity>) {
    if found.is_empty() {
        return;
    }
    let names = found
        .iter()
        .map(|(user_id, identity)| (user_id.clone(), name_to_write(identity)))
        .collect();
    let db = engine.db.clone();
    run_in_background("noms des membres", async move {
        write_names(&db, &data_id, names).await
    });
}

fn name_to_write(identity: &Identity) -> ActiveModel {
    ActiveModel {
        username: Set(Some(identity.username.clone())),
        display_name: Set(Some(identity.display_name.clone())),
        avatar_url: Set(identity.avatar_url.clone()),
        updated_at: Set(now()),
        ..Default::default()
    }
}

/// Names the lines that have no name; one already there is never replaced.
async fn write_names(
    db: &ADb,
    data_id: &str,
    names: Vec<(String, ActiveModel)>,
) -> Result<(), DbErr> {
    for (user_id, name) in names {
        Entity::update_many()
            .set(name)
            .filter(Column::GuildId.eq(data_id))
            .filter(Column::UserId.eq(user_id))
            .filter(Column::Username.is_null())
            .exec(db)
            .await?;
    }
    Ok(())
}
