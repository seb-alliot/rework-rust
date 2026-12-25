//! `GET /api/dashboard/guilds/{guild_id}/members/identities?ids=`: the name,
//! the picture, the server tag and the boost of the members a page shows. The
//! database answers for most of them, then the directory the bot keeps in
//! Redis; Discord is asked for those neither names, and their name is then
//! written in the database: the search needs it.
mod asked_of_discord;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};

use crate::member_file::member_profile::MEMBERS;
use asked_of_discord::ask_discord;
use base::{
    cache::member_directory::{self, DirectoryMember, ServerTag},
    common::{web::response::Failure, writing::format::iso_date},
    discord::people::identities::tag_badge,
};
use entities_servers::member_profile::{Column, Entity};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};

pub(crate) use asked_of_discord::keep_names;

const MOST_IDENTITIES: usize = 100;

const IMAGE_SIZE: u16 = 256;

#[derive(Deserialize)]
pub struct Wanted {
    #[serde(default)]
    ids: String,
}

/// Who a member is, as every page shows them.
pub(crate) struct Identity {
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
        .map(|(user_id, identity)| (user_id, identity_as_json(identity)))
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

fn shown_tag(guild_id: &str, tag: &str, badge: Option<&str>) -> ServerTag {
    let badge = badge.filter(|badge| !badge.is_empty());
    ServerTag {
        guild_id: guild_id.to_string(),
        tag: tag.to_string(),
        badge_url: badge.map(|badge| tag_badge(guild_id, badge)),
    }
}

fn identity_as_json(identity: Identity) -> Value {
    json!({
        "username": identity.username,
        "displayName": identity.display_name,
        "avatarUrl": identity.avatar_url,
        "serverTag": identity.server_tag,
        "boostingSince": identity.boosting_since,
    })
}
