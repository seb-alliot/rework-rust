//! `GET /reputation/votes`: every thanks, and the points the staff gave or
//! took.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};
use sea_orm::Condition;

use super::{PICTURE, REPUTATION, start_of};
use crate::{
    common::{
        format::{is_discord_id, iso_date},
        page_cursor,
        request::non_empty,
        response::Failure,
    },
    discord::identities,
    entities::reputation_vote::{Column, Entity, ReputationVoteKind},
    guild::{access::InGuild, features::sections::Sections, network::data_server},
};

const PAGE: usize = 25;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Asked {
    #[serde(default, deserialize_with = "non_empty")]
    period: Option<String>,
    /// Who gave or received.
    #[serde(default, deserialize_with = "non_empty")]
    user_id: Option<String>,
    #[serde(default, deserialize_with = "non_empty")]
    cursor: Option<String>,
}

/// `GET /reputation/votes?period=&userId=&cursor=`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, REPUTATION).await?;
    let refused = |why: &str| Failure::refused(StatusCode::BAD_REQUEST, &t(why));
    if asked
        .user_id
        .as_deref()
        .is_some_and(|id| !is_discord_id(id))
    {
        return Err(refused("api.member_identifier_invalid"));
    }
    let after = match asked.cursor.as_deref() {
        Some(cursor) => {
            Some(page_cursor::after_date(cursor).ok_or_else(|| refused("api.cursor_invalid"))?)
        }
        None => None,
    };

    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let mut votes = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::CreatedAt)
        .order_by_desc(Column::Id)
        .limit(PAGE as u64 + 1);
    if let Some(since) = start_of(asked.period.as_deref()) {
        votes = votes.filter(Column::CreatedAt.gte(since));
    }
    if let Some(user_id) = asked.user_id.as_deref() {
        let involved = Condition::any()
            .add(Column::GiverId.eq(user_id))
            .add(Column::ReceiverId.eq(user_id));
        votes = votes.filter(involved);
    }
    if let Some(after) = after {
        votes = votes.filter(after.under(Column::CreatedAt, Column::Id));
    }
    let mut votes = votes.all(db).await?;
    // One more line than shown says whether the list goes on.
    let goes_on = votes.len() > PAGE;
    votes.truncate(PAGE);
    let next = votes
        .last()
        .filter(|_| goes_on)
        .map(|last| page_cursor::of_date(&last.created_at, &last.id));

    let user_ids = identities::once_each(
        votes
            .iter()
            .flat_map(|vote| [vote.giver_id.as_str(), vote.receiver_id.as_str()]),
    );
    let known = identities::of_members(db, guild_id, &user_ids, PICTURE).await?;
    let votes: Vec<Value> = votes
        .iter()
        .map(|vote| {
            let (giver, giver_picture) = identities::shown_of(&known, &vote.giver_id);
            let (receiver, receiver_picture) = identities::shown_of(&known, &vote.receiver_id);
            let kind = match vote.kind {
                ReputationVoteKind::Vote => "VOTE",
                ReputationVoteKind::Adjustment => "ADJUSTMENT",
            };
            let message_url = match (vote.channel_id.as_deref(), vote.message_id.as_deref()) {
                (Some(channel_id), Some(message_id))
                    if !channel_id.is_empty() && !message_id.is_empty() =>
                {
                    Some(format!(
                        "https://discord.com/channels/{guild_id}/{channel_id}/{message_id}"
                    ))
                }
                _ => None,
            };
            json!({
                "id": vote.id,
                "kind": kind,
                "value": vote.value,
                "giverId": vote.giver_id,
                "receiverId": vote.receiver_id,
                "reason": vote.reason,
                "channelId": vote.channel_id,
                "messageId": vote.message_id,
                "createdAt": iso_date(&vote.created_at),
                "giverName": giver,
                "giverAvatarUrl": giver_picture,
                "receiverName": receiver,
                "receiverAvatarUrl": receiver_picture,
                "messageUrl": message_url,
            })
        })
        .collect();
    Ok(Json(json!({ "nextCursor": next, "votes": votes })).into_response())
}
