//! The best inviters, and the suspended ones.
use std::collections::{HashMap, hash_map::Entry};

use runique::chrono::{DateTime, Utc};
use runique::prelude::*;

use super::{
    figures::{date, relative},
    invites_tab::Where,
};
use crate::saved::Listed;
use dashboard_frame::people::shown_members::ShownMember;
use tools::writing::translated_texts::{number, text, text_with};

const TOP_INVITERS: usize = 6;

#[derive(Serialize)]
pub struct Inviter {
    rank: usize,
    open_title: String,
    member: ShownMember,
    last_join: String,
    pub(super) joined: String,
}

/// The six who brought the most. The bot counts them by id and name: someone
/// renamed came twice, added up here.
pub fn top_inviters(listed: &Listed, at: &Where) -> Vec<Inviter> {
    struct Total<'a> {
        id: &'a str,
        name: Option<&'a str>,
        avatar: Option<&'a str>,
        joined: i64,
        last: Option<DateTime<Utc>>,
    }
    let mut totals: Vec<Total> = Vec::new();
    let mut places: HashMap<&str, usize> = HashMap::new();
    for usage in &listed.inviter_usage {
        let name = usage.inviter_tag.as_deref().filter(|name| !name.is_empty());
        match places.entry(&usage.inviter_id) {
            Entry::Occupied(place) => {
                let total = &mut totals[*place.get()];
                total.joined += usage.count.all;
                if usage.max.joined_at > total.last {
                    total.last = usage.max.joined_at;
                    total.name = name.or(total.name);
                }
                total.avatar = total.avatar.or(usage.avatar_url.as_deref());
            }
            Entry::Vacant(place) => {
                place.insert(totals.len());
                totals.push(Total {
                    id: &usage.inviter_id,
                    name,
                    avatar: usage.avatar_url.as_deref(),
                    joined: usage.count.all,
                    last: usage.max.joined_at,
                });
            }
        }
    }
    totals.sort_by_key(|total| std::cmp::Reverse(total.joined));
    totals
        .into_iter()
        .take(TOP_INVITERS)
        .enumerate()
        .map(|(rank, total)| {
            let fallback = text_with("iv_user_fallback", &[("id", total.id)]);
            let name = total.name.unwrap_or(&fallback);
            Inviter {
                rank: rank + 1,
                open_title: text_with("sx_open_member", &[("name", name)]),
                member: at.members.show(total.id, Some(name), total.avatar),
                last_join: format!(
                    "{} {}",
                    text("iv_last_join_short"),
                    relative(total.last, at.zone)
                ),
                joined: number(total.joined),
            }
        })
        .collect()
}

#[derive(Serialize)]
pub struct Suspended<'a> {
    id: &'a str,
    member: ShownMember,
    reason: String,
    since: String,
}

pub fn suspended<'a>(listed: &'a Listed, at: &Where) -> Vec<Suspended<'a>> {
    listed
        .suspended_inviters
        .iter()
        .map(|inviter| Suspended {
            id: &inviter.user_id,
            member: at
                .members
                .show(&inviter.user_id, inviter.user_tag.as_deref(), None),
            reason: inviter
                .reason
                .as_deref()
                .filter(|reason| !reason.is_empty())
                .map_or_else(|| text("iv_no_reason"), str::to_string),
            since: date(inviter.created_at, at.zone),
        })
        .collect()
}
