//! `GET /api/dashboard/guilds/{guild_id}/invitations`: the invite links of a
//! server, who may no longer make any, and whom each one brought.
//!
//! Suspending an inviter and removing their links stay with the bot, which
//! deletes the links on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use crate::{
    common::{format::iso_date, response::Failure, whole_row::whole_row},
    discord::identities::{of_members, once_each, shown_of},
    entities::{guild_invite as link, member_invite as arrival, suspended_inviter as suspended},
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
    },
};

/// The section that opens the page: it has no module of its own.
const MEMBERS: &str = "members";
const PICTURE: u16 = 256;

/// The arrivals of a link: how many, how many left since, and the last one.
type ByLink = (Option<String>, i64, i64, Option<NaiveDateTime>);
type ByInviter = (String, Option<String>, i64, i64, Option<NaiveDateTime>);

fn counted(joined: i64, left: i64) -> Value {
    json!({ "_all": joined, "leftAt": left })
}

fn last(joined_at: Option<NaiveDateTime>) -> Value {
    json!({ "joinedAt": joined_at.as_ref().map(iso_date) })
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    if !member.access.can_manage_settings() {
        let sections = Sections::of_any_module(db, &member).await?;
        if !sections.rights(MEMBERS).can_view {
            return Err(sections::closed(MEMBERS));
        }
    }
    let guild_id = member.guild_id.as_str();

    let links = link::Entity::find()
        .filter(link::Column::GuildId.eq(guild_id))
        .order_by_desc(link::Column::CreatedAt)
        .all(db);
    let suspended = suspended::Entity::find()
        .filter(suspended::Column::GuildId.eq(guild_id))
        .order_by_desc(suspended::Column::CreatedAt)
        .all(db);
    let by_link = arrival::Entity::find()
        .select_only()
        .column(arrival::Column::InviteCode)
        .column_as(arrival::Column::Id.count(), "joined")
        .column_as(arrival::Column::LeftAt.count(), "gone")
        .column_as(arrival::Column::JoinedAt.max(), "last")
        .filter(arrival::Column::GuildId.eq(guild_id))
        .group_by(arrival::Column::InviteCode)
        .into_tuple::<ByLink>()
        .all(db);
    let by_inviter = arrival::Entity::find()
        .select_only()
        .columns([arrival::Column::InviterId, arrival::Column::InviterTag])
        .column_as(arrival::Column::Id.count(), "joined")
        .column_as(arrival::Column::LeftAt.count(), "gone")
        .column_as(arrival::Column::JoinedAt.max(), "last")
        .filter(arrival::Column::GuildId.eq(guild_id))
        .filter(arrival::Column::InviterId.is_not_null())
        .group_by(arrival::Column::InviterId)
        .group_by(arrival::Column::InviterTag)
        .into_tuple::<ByInviter>()
        .all(db);
    let (links, suspended, by_link, by_inviter) =
        tokio::try_join!(links, suspended, by_link, by_inviter)?;

    let inviters = once_each(by_inviter.iter().map(|(id, ..)| id.as_str()));
    let who = of_members(db, guild_id, &inviters, PICTURE)
        .await
        .unwrap_or_default();

    // Every arrival is under a link, or under none: their sum is the total.
    let total_joined: i64 = by_link.iter().map(|(_, joined, ..)| joined).sum();
    let total_left: i64 = by_link.iter().map(|(_, _, left, _)| left).sum();
    let invite_usage: Vec<Value> = by_link
        .into_iter()
        .map(|(code, joined, left, last_at)| {
            json!({
                "inviteCode": code,
                "_count": counted(joined, left),
                "_max": last(last_at),
            })
        })
        .collect();
    let inviter_usage: Vec<Value> = by_inviter
        .iter()
        .map(|(id, tag, joined, left, last_at)| {
            let (_, picture) = shown_of(&who, id);
            json!({
                "inviterId": id,
                "inviterTag": tag,
                "_count": counted(*joined, *left),
                "_max": last(*last_at),
                "avatarUrl": picture,
            })
        })
        .collect();
    let links: Vec<Value> = links.iter().map(whole_row).collect();
    let suspended: Vec<Value> = suspended.iter().map(whole_row).collect();
    Ok(Json(json!({
        "invitations": links,
        "suspendedInviters": suspended,
        "inviteUsage": invite_usage,
        "inviterUsage": inviter_usage,
        "summary": { "totalJoined": total_joined, "totalLeft": total_left },
    }))
    .into_response())
}
