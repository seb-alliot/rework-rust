//! What a member of the staff needs to answer: who they answer as, and the
//! macros, filled for the ticket.
use runique::prelude::*;

use super::{
    DISCORD_IMAGES, Reader,
    bot_answers::{Detail, Macros, PageConfig},
    wording::{default_avatar, initial},
};
use guild_tickets as tickets;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    page::member_visit::Visit,
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub(super) struct Composer {
    me: Identity,
    profiles: Vec<Identity>,
    macros: Vec<ShownMacro>,
}

#[derive(Serialize)]
struct Identity {
    id: String,
    name: String,
    avatar: Option<String>,
    initial: String,
    reply_as: String,
}

#[derive(Serialize)]
struct ShownMacro {
    name: String,
    content: String,
}

/// For a ticket still open.
pub(super) async fn composer_of(
    visit: &Visit,
    reader: &Reader<'_>,
    detail: &Detail,
    config: Option<&PageConfig>,
) -> Composer {
    let ticket = &detail.row;
    let me = &visit.member.session;
    let name = me.username.clone();
    let avatar = me
        .avatar
        .as_deref()
        .map(|hash| {
            let format = if hash.starts_with("a_") { "gif" } else { "png" };
            format!("{DISCORD_IMAGES}avatars/{}/{hash}.{format}", me.user_id)
        })
        .unwrap_or_else(|| default_avatar(&me.user_id));
    let macros = read_answer::<Macros>(tickets::setup::macros::read(
        visit.engine(),
        visit.member.clone(),
    ))
    .await;
    let variables = [
        ("user", format!("<@{}>", ticket.user_id)),
        ("staff", name.clone()),
        ("ticket_id", ticket.id.clone()),
        (
            "ticket_type",
            ticket.ticket_type_label.clone().unwrap_or_default(),
        ),
        (
            "ticket_channel",
            detail
                .channel_id
                .as_deref()
                .filter(|id| !id.is_empty())
                .map(|id| format!("<#{id}>"))
                .unwrap_or_default(),
        ),
        ("server", reader.guild_name.to_string()),
    ];
    let fill = |content: &str| {
        variables
            .iter()
            .fold(content.to_string(), |content, (key, value)| {
                content.replace(&format!("{{{key}}}"), value)
            })
    };
    let me_identity = Identity {
        id: String::new(),
        initial: initial(&name),
        reply_as: text_with("tkt2_reply_as", &[("name", &text("tickets_reply_as_me"))]),
        name,
        avatar: Some(avatar),
    };
    Composer {
        me: me_identity,
        profiles: config
            .and_then(|config| config.ticket_reply_profiles.as_ref())
            .map(|profiles| {
                profiles
                    .iter()
                    .map(|profile| Identity {
                        id: profile.id.clone(),
                        initial: initial(&profile.name),
                        reply_as: text_with("tkt2_reply_as", &[("name", &profile.name)]),
                        name: profile.name.clone(),
                        avatar: profile.avatar_url.clone(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        macros: macros
            .map(|macros| {
                macros
                    .macros
                    .into_iter()
                    .filter(|each| each.active != Some(false))
                    .map(|each| ShownMacro {
                        name: each.name,
                        content: fill(&each.content),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}
