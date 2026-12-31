//! What a member of the staff needs to answer: who they answer as, and the
//! macros, filled for the ticket.
use runique::prelude::*;

use super::{
    DISCORD_IMAGES, Reader,
    bot_answers::{Detail, Macros, ReplyProfile},
    wording::default_avatar,
};
use base_writing::{format::initial, sent_values::Filled};
use dashboard_frame::visit::member_visit::Visit;
use guild_tickets as tickets;
use tools::{
    answers::route_answers::read_answer,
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

/// The prepared answers of the server.
pub(super) async fn read_macros(visit: &Visit) -> Option<Macros> {
    let macros = tickets::setup::macros::read(visit.engine(), visit.member.clone());
    read_answer(macros).await
}

fn reply_as(name: &str) -> String {
    text_with("tkt2_reply_as", &[("name", name)])
}

impl Composer {
    /// For a ticket still open.
    pub(super) fn of(
        reader: &Reader<'_>,
        detail: &Detail,
        profiles: Option<Vec<ReplyProfile>>,
        macros: Option<Macros>,
    ) -> Self {
        let ticket = &detail.row;
        let me = &reader.visit.member.session;
        let avatar = match &me.avatar {
            Some(hash) => {
                let format = if hash.starts_with("a_") { "gif" } else { "png" };
                format!("{DISCORD_IMAGES}avatars/{}/{hash}.{format}", me.user_id)
            }
            None => default_avatar(&me.user_id),
        };
        let user = format!("<@{}>", ticket.user_id);
        let channel = detail.channel_id.filled();
        let channel = channel.map(|id| format!("<#{id}>")).unwrap_or_default();
        let variables = [
            ("{user}", user.as_str()),
            ("{staff}", &me.username),
            ("{ticket_id}", &ticket.id),
            (
                "{ticket_type}",
                ticket.ticket_type_label.as_deref().unwrap_or_default(),
            ),
            ("{ticket_channel}", &channel),
            ("{server}", &reader.state.guild_name),
        ];
        let fill = |content: String| {
            variables.iter().fold(content, |content, (mark, value)| {
                if content.contains(mark) {
                    content.replace(mark, value)
                } else {
                    content
                }
            })
        };
        let macros = macros.map(|answer| answer.macros).unwrap_or_default();
        let profiles = profiles.unwrap_or_default().into_iter();
        Self {
            me: Identity {
                id: String::new(),
                name: me.username.clone(),
                avatar: Some(avatar),
                initial: initial(&me.username),
                reply_as: reply_as(&text("tickets_reply_as_me")),
            },
            profiles: profiles
                .map(|profile| Identity {
                    initial: initial(&profile.name),
                    reply_as: reply_as(&profile.name),
                    id: profile.id,
                    name: profile.name,
                    avatar: profile.avatar_url,
                })
                .collect(),
            macros: macros
                .into_iter()
                .filter(|each| each.active != Some(false))
                .map(|each| ShownMacro {
                    name: each.name,
                    content: fill(each.content),
                })
                .collect(),
        }
    }
}
