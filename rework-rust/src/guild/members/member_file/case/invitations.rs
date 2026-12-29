//! How the member came, and what their own invitations brought.
use runique::sea_orm::Condition;
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_query::{ExprTrait, Func};

use super::{About, logs::Written};
use crate::member_file::banner::in_time;
use base_cache::member_directory;
use base_discord::server_content::server;
use base_discord_people::identities::{account_avatar, resized, usual_avatar};
use base_writing::format::IsoDate;
use entities_measures::{guild_invite as link, member_invite as arrival};
use entities_servers::member_profile as profile;

const MOST_CREATED: u64 = 100;
const PICTURE: u16 = 64;

/// The invitation the member came by.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct CameBy {
    code: Option<String>,
    inviter_id: Option<String>,
    inviter_tag: Option<String>,
    inviter_avatar_url: Option<String>,
    joined_at: Option<IsoDate>,
}

/// Their latest arrival.
pub(super) async fn latest(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Option<arrival::Model>, DbErr> {
    search!(arrival::Entity => GuildId eq guild_id, UserId eq user_id, desc JoinedAt)
        .first(db)
        .await
}

/// `written` is what the journal says of it, for an arrival the database doesn't have.
pub(super) async fn came_by(
    about: About<'_>,
    latest: Option<arrival::Model>,
    written: Option<Written>,
    joined_at: Option<NaiveDateTime>,
) -> Result<Option<CameBy>, DbErr> {
    let mut came = match (latest, written) {
        (Some(latest), _) => CameBy {
            code: latest.invite_code,
            inviter_id: latest.inviter_id,
            inviter_tag: latest.inviter_tag,
            inviter_avatar_url: None,
            joined_at: Some(IsoDate(latest.joined_at)),
        },
        (None, Some(written)) => CameBy {
            code: written.code,
            inviter_id: written.inviter_id,
            inviter_tag: written.inviter_tag,
            inviter_avatar_url: None,
            joined_at: joined_at.map(IsoDate),
        },
        (None, None) => return Ok(None),
    };
    // Without an identifier, the page couldn't link to the sheet of the inviter.
    if came.inviter_id.is_none()
        && let Some(tag) = &came.inviter_tag
    {
        came.inviter_id = named(about, tag).await?;
    }
    if let Some(inviter_id) = came.inviter_id.clone() {
        let (tag, picture) = inviter(about, &inviter_id).await?;
        came.inviter_avatar_url = picture;
        let unnamed = || tf("api.unnamed_user", &[&inviter_id]);
        came.inviter_tag = Some(tag.or(came.inviter_tag).unwrap_or_else(unnamed));
    }
    Ok(Some(came))
}

/// The member known under `name`, whichever of their names it is.
async fn named(about: About<'_>, name: &str) -> Result<Option<String>, DbErr> {
    let name = name.trim_start_matches('@').trim().to_lowercase();
    if name.is_empty() {
        return Ok(None);
    }
    let is_named = [
        profile::Column::UserTag,
        profile::Column::Username,
        profile::Column::DisplayName,
        profile::Column::GlobalName,
    ]
    .into_iter()
    .fold(Condition::any(), |any, column| {
        any.add(Expr::from(Func::lower(Expr::col(column))).eq(name.as_str()))
    });
    profile::Entity::find()
        .filter(profile::Column::GuildId.eq(about.data_id))
        .filter(is_named)
        .select_only()
        .column(profile::Column::UserId)
        .into_tuple()
        .one(about.db)
        .await
}

/// The name and the picture of the inviter: from the bot, from Discord, else from what
/// the database kept.
async fn inviter(
    about: About<'_>,
    user_id: &str,
) -> Result<(Option<String>, Option<String>), DbErr> {
    let met = member_directory::members(about.engine, about.guild_id, &[user_id]).await;
    if let Some(met) = met.get(user_id) {
        let picture = met.avatar_url.clone();
        let picture = picture.map(|picture| resized(picture, PICTURE));
        return Ok((Some(met.username.clone()), picture));
    }
    if let Some(account) = in_time(server::ask_user(user_id)).await {
        let picture = account_avatar(&account, PICTURE);
        let picture = picture.unwrap_or_else(|| usual_avatar(user_id));
        return Ok((Some(account.tag()), Some(picture)));
    }
    let kept: Option<profile::Model> =
        search!(profile::Entity => GuildId eq about.data_id, UserId eq user_id)
            .first(about.db)
            .await?;
    Ok(kept.map_or((None, None), |kept| {
        let name = [kept.display_name, kept.user_tag, kept.username];
        let name = name.into_iter().flatten().find(|name| !name.is_empty());
        (name, kept.avatar_url)
    }))
}

/// An invitation the member made.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Created {
    code: String,
    source_label: Option<String>,
    uses: i32,
    joined: i64,
    left: i64,
    created_at: IsoDate,
    expires_at: Option<IsoDate>,
    is_deleted: bool,
    is_suspended: bool,
}

pub(super) async fn created(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Vec<Created>, DbErr> {
    let links = search!(link::Entity => GuildId eq guild_id, InviterId eq user_id, desc CreatedAt)
        .limit(MOST_CREATED)
        .all(db)
        .await?;
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let brought: Vec<(String, i64, i64)> = arrival::Entity::find()
        .select_only()
        .column(arrival::Column::InviteCode)
        .column_as(arrival::Column::Id.count(), "joined")
        .column_as(arrival::Column::LeftAt.count(), "gone")
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::InviteCode.is_in(links.iter().map(|link| link.code.as_str())))
        .group_by(arrival::Column::InviteCode)
        .into_tuple()
        .all(db)
        .await?;
    let brought: HashMap<String, (i64, i64)> = brought
        .into_iter()
        .map(|(code, joined, left)| (code, (joined, left)))
        .collect();
    let created = links.into_iter().map(|link| {
        let (joined, left) = brought.get(&link.code).copied().unwrap_or_default();
        Created {
            joined,
            left,
            code: link.code,
            source_label: link.source_label,
            uses: link.uses,
            created_at: IsoDate(link.created_at),
            expires_at: link.expires_at.map(IsoDate),
            is_deleted: link.is_deleted,
            is_suspended: link.is_suspended,
        }
    });
    Ok(created.collect())
}
