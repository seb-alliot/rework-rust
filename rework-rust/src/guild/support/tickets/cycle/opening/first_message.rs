//! What the bot writes first in a ticket: the welcome of its type, then the answers the
//! staff keeps ready for every opening.
// Bot: ticketService.ts, `buildTicketWelcomeContainer`; ticketMacroService.ts,
// `sendAutoMacros`.
use runique::prelude::*;
use sea_query::ExprTrait;

use super::order::Order;
use crate::cycle::{
    limits::{panel_types::colour, support_hours},
    replaced, said,
    staff_work::{
        buttons::staff_buttons,
        ready_texts::{Place, filled},
    },
};
use base_database::db::now;
use base_discord::requests::messages::{self, Embed, Mentions, Message};
use base_writing::sent_values::cut_text;
use entities_support::{ticket::Model, ticket_macro as ready};

const LONGEST_TITLE: usize = 256;
const LONGEST_FOOT: usize = 2048;
const LONGEST_WELCOME: usize = 4000;

/// How the automatic answers name who writes them: nobody has the ticket yet.
const STAFF: &str = "le staff";

/// The welcome of the ticket, which mentions its team: `ping`, written `mention`.
pub(super) fn welcome(
    order: &Order<'_>,
    ticket: &Model,
    ping: Vec<String>,
    mention: Option<&str>,
) -> Message {
    let (kind, settings, lang) = (order.kind, order.settings, order.lang);
    let user = format!("<@{}>", order.user.id);
    let label = match kind.label.as_str() {
        "" => "Ticket",
        label => label,
    };
    let values = [
        ("user", user.as_str()),
        ("username", order.user.username),
        ("staff_mention", mention.unwrap_or_default()),
        ("type_label", label),
        ("ticket_id", &ticket.id),
        ("reason", order.reason),
        ("description", order.description),
    ];
    // The text of the type, else the one of the server, else the bot's.
    let written = |of_type: &Option<String>, of_server: &str, usual: &str| {
        let of_server = Some(of_server.trim()).filter(|text| !text.is_empty());
        let text = match of_type.as_deref().or(of_server) {
            Some(text) => text.to_string(),
            None => said(lang, usual),
        };
        replaced(&text, &values)
    };
    let title = written(
        &kind.welcome_title,
        &settings.ticket_welcome_title,
        "ticket_default_welcome_title",
    );
    let text = written(
        &kind.welcome_desc,
        &settings.ticket_welcome_desc,
        "ticket_default_welcome_desc",
    );
    let foot = written(
        &kind.embed_footer,
        &settings.ticket_welcome_footer,
        "ticket_default_welcome_footer",
    );
    let text = match support_hours::notice(settings, lang) {
        Some(notice) => {
            let left = LONGEST_WELCOME.saturating_sub(notice.encode_utf16().count() + 2);
            format!("{}\n\n{notice}", cut_text(&text, left))
        }
        None => cut_text(&text, LONGEST_WELCOME).to_string(),
    };
    let picture = |of_type: &Option<String>, of_server: &Option<String>| {
        let picture = of_type.clone().or_else(|| of_server.clone());
        picture.filter(|url| !url.is_empty())
    };
    let color = kind.embed_color.as_deref();
    let embed = Embed {
        title: cut_text(&title, LONGEST_TITLE).to_string(),
        description: Some(text),
        color: colour(color.unwrap_or(&settings.ticket_welcome_color)),
        footer: Some(cut_text(&foot, LONGEST_FOOT).to_string()),
        thumbnail: picture(&kind.embed_thumbnail, &settings.ticket_welcome_thumbnail),
        image: picture(&kind.embed_image, &settings.ticket_welcome_image),
        ..Embed::default()
    };
    Message::embed(embed)
        .with_components(vec![staff_buttons(&ticket.id, lang, Some("claim"))])
        .notifying(Mentions::Only {
            users: vec![order.user.id.to_string()],
            roles: ping,
        })
}

/// Posts the answers the server sends at every opening. Only their text: what they do
/// besides would close a ticket just opened. A failure is only logged.
pub(super) async fn send_ready_answers(
    engine: &AEngine,
    order: &Order<'_>,
    ticket: &Model,
    channel_id: &str,
    server_name: &str,
) {
    let answers = search!(ready::Entity =>
        GuildId eq order.data_id,
        Enabled eq true,
        AutoSendOnOpen eq true,
        asc Position,
    )
    .all(&engine.db)
    .await;
    let mut answers = match answers {
        Ok(answers) => answers,
        Err(error) => {
            tracing::error!(%error, "réponses automatiques des tickets illisibles");
            return;
        }
    };
    answers.retain(|answer| {
        let types = answer.ticket_type_ids.as_deref().unwrap_or_default();
        types.is_empty()
            || ticket
                .ticket_type_id
                .as_ref()
                .is_some_and(|id| types.contains(id))
    });
    if answers.is_empty() {
        return;
    }
    let guild_id = ticket.staff_server_guild_id.as_deref();
    let place = Place {
        guild_id: guild_id.unwrap_or(order.guild_id),
        channel_id,
        server_name,
    };
    for answer in &answers {
        let text = Message::text(filled(&answer.content, ticket, STAFF, &place));
        if let Err(error) = messages::post(channel_id, &text).await {
            tracing::error!(%error, answer_id = %answer.id, "réponse automatique non envoyée");
        }
    }

    let ids = answers.iter().map(|answer| answer.id.as_str());
    let used = ready::Column::UsageCount;
    let counted = ready::Entity::update_many()
        .col_expr(used, Expr::col(used).add(1))
        .col_expr(ready::Column::LastUsedAt, Expr::value(now()))
        .col_expr(ready::Column::UpdatedAt, Expr::value(now()))
        .filter(ready::Column::Id.is_in(ids))
        .exec(&engine.db)
        .await;
    if let Err(error) = counted {
        tracing::warn!(%error, "usage des réponses automatiques non compté");
    }
}
