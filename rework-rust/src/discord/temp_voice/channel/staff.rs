//! The entrance the staff keeps in a channel closed to `@everyone`. Nothing is taken back
//! when it opens again: it bothers nobody.
use base_discord::{
    requests::changes::Target,
    rights::permissions::{CONNECT, VIEW_CHANNEL},
    server_content::{channel_rules::RuleChange, server},
};
use runique::prelude::tracing;

use super::OnDiscord;
use crate::around::Around;

const ENTRANCE: RuleChange = RuleChange {
    allow: VIEW_CHANNEL | CONNECT,
    deny: 0,
    unset: 0,
};

fn is_let_in(channel: &OnDiscord, id: &str) -> bool {
    channel.rules.of(id).0 & ENTRANCE.allow == ENTRANCE.allow
}

/// `acting_id` is who closes the channel of `owner_id`, if anyone: they get an entrance by
/// name only when nothing else lets them in, as it counts them among the trusted.
pub async fn keep_staff_in(
    around: &Around,
    channel: &mut OnDiscord,
    owner_id: &str,
    acting_id: Option<&str>,
) {
    for role_id in around.staff_role_ids() {
        if !is_let_in(channel, role_id) {
            channel.try_to_write(Target::Role(role_id), ENTRANCE).await;
        }
    }
    let Some(acting_id) = acting_id.filter(|id| *id != owner_id) else {
        return;
    };
    if !is_let_in(channel, acting_id) && !enters_alone(around, acting_id).await {
        let acting = Target::Member(acting_id);
        channel.try_to_write(acting, ENTRANCE).await;
    }
}

/// Someone who can't be read doesn't: better one rule too many than leaving them outside.
async fn enters_alone(around: &Around, member_id: &str) -> bool {
    let guild_id = around.guild_id.as_str();
    match server::member(guild_id, member_id).await {
        Ok(member) => (*member).as_ref().is_some_and(|member| {
            let mut roles = around.staff_role_ids().into_iter();
            around.is_admin(member) || roles.any(|id| member.has_role(id))
        }),
        Err(error) => {
            tracing::warn!(%error, guild_id, member_id, "membre du staff illisible");
            false
        }
    }
}
