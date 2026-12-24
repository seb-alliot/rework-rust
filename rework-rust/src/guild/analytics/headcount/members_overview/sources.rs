//! Where the newcomers come from: the kinds of link, the links, the inviters.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    SHOWN_INVITERS, SHOWN_LINKS,
    arrivals::{Arrival, ByInviter, ByLink, Came, left_within_a_day},
};
use crate::AVATAR_SIZE;
use base::discord::people::present_members::{known_members, usual_picture};

/// The arrivals, by what brought them.
pub(super) struct Sources<'a> {
    /// In the order of `SOURCES`.
    pub(super) kinds: [Came; 4],
    pub(super) links: HashMap<&'a str, ByLink<'a>>,
    pub(super) inviters: HashMap<&'a str, ByInviter<'a>>,
}

impl<'a> Sources<'a> {
    pub(super) fn of(
        arrivals: &'a [Arrival],
        labels: &HashMap<&str, &str>,
        vanity: Option<&str>,
    ) -> Self {
        let mut sources: [Came; 4] = Default::default();
        let mut links: HashMap<&str, ByLink<'a>> = HashMap::new();
        let mut inviters: HashMap<&str, ByInviter<'a>> = HashMap::new();
        for (code, inviter, tag, joined_at, left_at) in arrivals {
            let stays = left_at.is_none();
            let code = code.as_deref().filter(|code| !code.is_empty());
            let source = match code {
                None => 3,
                Some(code) if vanity == Some(code) => 1,
                Some(code) if labels.get(code).is_some_and(|label| !label.is_empty()) => 2,
                Some(_) => 0,
            };
            sources[source].add(stays);
            if let Some(code) = code {
                let link = links.entry(code).or_insert_with(|| ByLink {
                    inviter: inviter.as_deref(),
                    inviter_tag: tag.as_deref(),
                    came: Came::default(),
                });
                link.came.add(stays);
            }
            if let Some(inviter) = inviter.as_deref().filter(|id| !id.is_empty()) {
                let brought = inviters.entry(inviter).or_insert_with(|| ByInviter {
                    tag: tag.as_deref(),
                    ..Default::default()
                });
                brought.came.add(stays);
                if left_at.is_some_and(|left_at| left_within_a_day(*joined_at, left_at)) {
                    brought.left_at_once += 1;
                }
            }
        }
        Self {
            kinds: sources,
            links,
            inviters,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedLink<'a> {
    pub code: &'a str,
    pub label: Option<&'a &'a str>,
    pub inviter_id: Option<&'a str>,
    pub inviter_tag: Option<&'a str>,
    pub joined: i64,
    pub stayed: i64,
    pub retention: Option<f64>,
    pub is_vanity: bool,
}

/// The links that brought the most.
pub(super) fn shown_links<'a>(
    links: HashMap<&'a str, ByLink<'a>>,
    labels: &'a HashMap<&'a str, &'a str>,
    vanity: Option<&'a str>,
) -> Vec<ListedLink<'a>> {
    let mut links: Vec<(&str, ByLink<'_>)> = links.into_iter().collect();
    links.sort_by(|(code, one), (other_code, other)| {
        let by_joined = other.came.joined.cmp(&one.came.joined);
        by_joined.then_with(|| code.cmp(other_code))
    });
    links
        .into_iter()
        .take(SHOWN_LINKS)
        .map(|(code, link)| ListedLink {
            code,
            label: labels.get(code),
            inviter_id: link.inviter,
            inviter_tag: link.inviter_tag,
            joined: link.came.joined,
            stayed: link.came.stayed,
            retention: link.came.retention(),
            is_vanity: vanity == Some(code),
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownInviter {
    pub user_id: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub joined: i64,
    pub previous: i64,
    pub stayed: i64,
    pub retention: Option<f64>,
    pub left24h: i64,
}

/// Who brought the most, named, beside what they brought before.
pub(super) async fn shown_inviters(
    db: &ADb,
    guild_id: &str,
    inviters: HashMap<&str, ByInviter<'_>>,
    brought_before: Vec<(String, i64)>,
) -> Result<Vec<ShownInviter>, DbErr> {
    let mut inviters: Vec<(&str, ByInviter<'_>)> = inviters.into_iter().collect();
    inviters.sort_by(|(id, one), (other_id, other)| {
        let by_joined = other.came.joined.cmp(&one.came.joined);
        by_joined.then_with(|| id.cmp(other_id))
    });
    inviters.truncate(SHOWN_INVITERS);
    let ids: Vec<&str> = inviters.iter().map(|(id, _)| *id).collect();
    let who = known_members(db, guild_id, &ids, AVATAR_SIZE).await?;
    let brought_before: HashMap<String, i64> = brought_before.into_iter().collect();
    Ok(inviters
        .into_iter()
        .map(|(id, brought)| {
            let known = who.get(id);
            let name = known.and_then(|known| known.shown_name().or(known.account_name()));
            let picture = known.and_then(|known| {
                let is_here = known.shown_here().is_some();
                let chosen = known.picture().map(str::to_owned);
                chosen.or_else(|| is_here.then(|| usual_picture(id)))
            });
            ShownInviter {
                user_id: id.to_string(),
                name: name.or(brought.tag).map(String::from),
                avatar_url: picture,
                joined: brought.came.joined,
                previous: brought_before.get(id).copied().unwrap_or(0),
                stayed: brought.came.stayed,
                retention: brought.came.retention(),
                left24h: brought.left_at_once,
            }
        })
        .collect())
}
