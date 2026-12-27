//! `/api/dashboard/guilds/{guild_id}/invitations`: the invite links of a server, who may no longer make any, and whom each one brought.
//!
//! Suspending an inviter and removing their links stay with the bot, which
//! deletes the links on Discord.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::TransactionTrait;

use base_cache::shared_with_bot::forget_server_at_once;
use base_database::whole_row::whole_row;
use base_discord_people::identities::{name_and_picture, of_members, once_each};
use base_web::response::Failure;
use base_writing::format::{IsoDate, is_discord_id};
use entities_measures::{
    guild_invite as link, member_invite as arrival, suspended_inviter as suspended,
};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    journal,
};

/// The section that opens the page: it has no module of its own.
const MEMBERS: &str = "members";
const PICTURE: u16 = 256;

/// The arrivals of a link: how many, how many left since, and the last one.
type ByLink = (Option<String>, i64, i64, Option<NaiveDateTime>);
type ByInviter = (String, Option<String>, i64, i64, Option<NaiveDateTime>);

/// Who came, and who left since.
#[derive(Serialize)]
pub struct Arrivals {
    #[serde(rename = "_all")]
    joined: i64,
    #[serde(rename = "leftAt")]
    left: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownLastArrival {
    pub joined_at: Option<IsoDate>,
}

fn last_arrival(joined_at: Option<NaiveDateTime>) -> ShownLastArrival {
    ShownLastArrival {
        joined_at: joined_at.map(IsoDate),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitationsAnswer<'a> {
    pub invitations: Vec<Value>,
    pub suspended_inviters: Vec<Value>,
    pub invite_usage: Vec<ListedInviteUsage>,
    pub inviter_usage: Vec<ListedInvitation<'a>>,
    pub summary: InvitationsSummary,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitationsSummary {
    pub total_joined: i64,
    pub total_left: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedInvitation<'a> {
    pub inviter_id: &'a str,
    pub inviter_tag: Option<&'a str>,
    #[serde(rename = "_count")]
    pub _count: Arrivals,
    #[serde(rename = "_max")]
    pub _max: ShownLastArrival,
    pub avatar_url: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedInviteUsage {
    pub invite_code: Option<String>,
    #[serde(rename = "_count")]
    pub _count: Arrivals,
    #[serde(rename = "_max")]
    pub _max: ShownLastArrival,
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
    let invite_usage: Vec<_> = by_link
        .into_iter()
        .map(|(code, joined, left, last_at)| ListedInviteUsage {
            invite_code: code,
            _count: Arrivals { joined, left },
            _max: last_arrival(last_at),
        })
        .collect();
    let inviter_usage: Vec<_> = by_inviter
        .iter()
        .map(|(id, tag, joined, left, last_at)| {
            let (_, picture) = name_and_picture(&who, id);
            ListedInvitation {
                inviter_id: id,
                inviter_tag: tag.as_deref(),
                _count: Arrivals {
                    joined: *joined,
                    left: *left,
                },
                _max: last_arrival(*last_at),
                avatar_url: picture,
            }
        })
        .collect();
    let links: Vec<Value> = links.iter().map(whole_row).collect();
    let suspended: Vec<Value> = suspended.iter().map(whole_row).collect();
    Ok(Json(InvitationsAnswer {
        invitations: links,
        suspended_inviters: suspended,
        invite_usage,
        inviter_usage,
        summary: InvitationsSummary {
            total_joined,
            total_left,
        },
    })
    .into_response())
}

#[derive(Deserialize)]
pub struct InviterInPath {
    user_id: String,
}

/// `DELETE /invitations/suspended-inviters/{user_id}`: the member may make
/// links again, and those they had count again.
pub async fn restore_inviter(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(InviterInPath { user_id }): Path<InviterInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let sections = Sections::of_any_module(db, &member).await?;
    if !member.access.can_manage_settings() && !sections.rights(MEMBERS).can_delete {
        return Err(sections::admins_only());
    }
    if !is_discord_id(&user_id) {
        let why = t("api.member_identifier_invalid");
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let transaction = db.begin().await?;
    let removed = suspended::Entity::delete_many()
        .filter(suspended::Column::GuildId.eq(member.guild_id.as_str()))
        .filter(suspended::Column::UserId.eq(user_id.as_str()))
        .exec(&transaction)
        .await?;
    if removed.rows_affected == 0 {
        let why = t("api.suspended_inviter_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    link::Entity::update_many()
        .col_expr(link::Column::IsSuspended, Expr::value(false))
        .filter(link::Column::GuildId.eq(member.guild_id.as_str()))
        .filter(link::Column::InviterId.eq(user_id.as_str()))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;

    let details = format!("Créateur réhabilité : {user_id}. Ses invitations ont été restaurées.");
    let entry = journal::Entry {
        module: "Invitations",
        action: "Réhabilitation créateur d'invitations",
        details: &details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, &member, entry).await;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "ok": true })).into_response())
}
