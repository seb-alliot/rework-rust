//! Which servers a server refuses, and what in a message leads to one of them.
// Bot: otherServersFilter.ts, `isRefused`, `judgeMessage`.
use runique::translation::Lang;
use twilight_model::channel::message::MessageReferenceType;

use super::{
    invitations::{self, Leads},
    texts,
};
use discord_automod::message_filters::posted::Posted;
use entities_protection::raid_protection_config::Model as Settings;
use guild_moderation::bot_texts::said;

pub(super) const OFF: &str = "OFF";
/// Only the listed servers are refused.
const BLACKLIST: &str = "BLACKLIST";
/// All but the listed servers are refused.
const WHITELIST: &str = "WHITELIST";

pub(super) struct Refused {
    pub reason: String,
    /// Where it led.
    pub detail: String,
}

/// Whether `mode` refuses the server `server_id`, `None` when nobody knows which it is.
/// Never the server `own_id` itself.
pub(super) fn is_refused(
    settings: &Settings,
    mode: &str,
    own_id: &str,
    server_id: Option<&str>,
) -> bool {
    if server_id == Some(own_id) {
        return false;
    }
    // Each is written `id|name`.
    let listed = settings.other_servers.as_deref().unwrap_or_default();
    let mut listed = listed.iter().filter_map(|server| server.split('|').next());
    match mode {
        BLACKLIST => server_id.is_some_and(|id| listed.any(|listed| listed == id)),
        WHITELIST => server_id.is_none_or(|id| listed.all(|listed| listed != id)),
        _ => false,
    }
}

/// What in the message the server refuses, if anything.
pub(super) async fn judge(posted: &Posted<'_>, settings: &Settings, lang: Lang) -> Option<Refused> {
    let texts = texts::of_message(posted.message);
    let refused = refused_invitation(posted.guild_id, settings, &texts, lang).await;
    refused.or_else(|| refused_origin(posted, settings, &texts, lang))
}

async fn refused_invitation(
    own_id: &str,
    settings: &Settings,
    texts: &[String],
    lang: Lang,
) -> Option<Refused> {
    let mode = settings.other_invites_mode.as_str();
    if !matches!(mode, BLACKLIST | WHITELIST) {
        return None;
    }
    let refuses_friends = match settings.other_friend_invites.as_str() {
        "BLOCK" => true,
        "ALLOW" => false,
        // As the invitations nobody listed.
        _ => mode == WHITELIST,
    };
    for code in texts::invitations_in(texts) {
        let leads = invitations::followed(code).await;
        let (is_refused, reason, name) = match &*leads {
            Leads::ToFriends => (
                refuses_friends,
                "x7_otherservers_friend_invite",
                String::new(),
            ),
            Leads::ToServer { id, name } => (
                is_refused(settings, mode, own_id, Some(id)),
                "x7_otherservers_server_invite",
                format!(" ({name})"),
            ),
            Leads::Nowhere => (
                is_refused(settings, mode, own_id, None),
                "x7_otherservers_server_invite",
                said(lang, "x7_otherservers_invalid_invite", &[]),
            ),
        };
        if is_refused {
            return Some(Refused {
                reason: said(lang, reason, &[]),
                detail: format!("discord.gg/{code}{name}"),
            });
        }
    }
    None
}

/// A message forwarded from a refused server, or a link to it.
fn refused_origin(
    posted: &Posted<'_>,
    settings: &Settings,
    texts: &[String],
    lang: Lang,
) -> Option<Refused> {
    let mode = settings.other_forwards_mode.as_str();
    let refuses = |id: &str| is_refused(settings, mode, posted.guild_id, Some(id));
    let refused = |reason: &str, id: &str| Refused {
        reason: said(lang, reason, &[]),
        detail: said(lang, "x7_otherservers_detail_server", &[("id", id)]),
    };
    let reference = posted.message.reference.as_ref();
    let forwarded = reference.filter(|reference| reference.kind == MessageReferenceType::Forward);
    let origin = forwarded.and_then(|reference| reference.guild_id);
    if let Some(id) = origin.map(|id| id.to_string()).filter(|id| refuses(id)) {
        return Some(refused("x7_otherservers_forwarded", &id));
    }
    let mut linked = texts::servers_linked_in(texts).into_iter();
    let id = linked.find(|id| refuses(id))?;
    Some(refused("x7_otherservers_link", id))
}
