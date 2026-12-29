//! The place of a channel among those listed with it.
use reqwest::Method;
use runique::prelude::Serialize;

use super::server::{Channel, Server, kind};
use crate::{
    DiscordError,
    requests::{api::change, checked_id},
};

/// The sorts of channels Discord lists together.
const WRITTEN: [u8; 4] = [kind::TEXT, kind::ANNOUNCEMENT, kind::FORUM, kind::MEDIA];

/// The channels listed with `channel`, itself included, from the first to the last:
/// those of its sort under its category.
pub fn listed_with<'a>(server: &'a Server, channel: &Channel) -> Vec<&'a Channel> {
    let is_written = WRITTEN.contains(&channel.kind);
    let is_category = channel.kind == kind::CATEGORY;
    let mut listed: Vec<&Channel> = server
        .channels
        .iter()
        .filter(|other| {
            let same_sort = if is_written {
                WRITTEN.contains(&other.kind)
            } else {
                other.kind == channel.kind
            };
            same_sort && (is_category || other.parent_id() == channel.parent_id())
        })
        .collect();
    listed.sort_by_key(|other| (other.position, other.id.parse::<u64>().unwrap_or(0)));
    listed
}

/// The rank of `channel` among those listed with it, from 0.
pub fn rank_of(server: &Server, channel: &Channel) -> usize {
    let listed = listed_with(server, channel);
    let rank = listed.iter().position(|other| other.id == channel.id);
    rank.unwrap_or(0)
}

/// Gives `channel` the rank `rank` among those listed with it. A rank past the last one
/// leaves it where it is.
pub async fn move_to_rank(
    server: &Server,
    channel: &Channel,
    rank: usize,
    reason: &str,
) -> Result<(), DiscordError> {
    #[derive(Serialize)]
    struct Place<'a> {
        id: &'a str,
        position: usize,
    }

    let mut listed = listed_with(server, channel);
    if let Some(now) = listed.iter().position(|other| other.id == channel.id)
        && rank < listed.len()
    {
        let moved = listed.remove(now);
        listed.insert(rank, moved);
    }
    let places: Vec<Place> = listed
        .iter()
        .enumerate()
        .map(|(position, channel)| Place {
            id: &channel.id,
            position,
        })
        .collect();
    let path = format!("/guilds/{}/channels", checked_id(server.id())?);
    change(Method::PATCH, &path, &places, reason).await?;
    Ok(())
}
