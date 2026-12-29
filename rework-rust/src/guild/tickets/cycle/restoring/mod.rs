//! Bringing back a ticket whose channel was deleted: another channel, where what its
//! transcript kept is said again.
// Bot: ticketLifecycleService.ts, `checkRestoreEligibility` and
// `restoreTicketFromTranscript`.
mod kept_messages;
mod replaying;

use runique::chrono::TimeDelta;
use runique::{
    prelude::*,
    translation::{Lang, t},
};

use super::{
    Actor, NotDone,
    archiving::{STAFF_RIGHTS, roles_there},
    embed, forget_archives, forget_automations,
    panel_types::PanelType,
    quotas::most_restored,
    replaced, said_with, ticket_channel,
};
use crate::{records::journal, setup::settings::TicketSettings};
use base_bot::told::live_updates::{self, tell_pages};
use base_database::db::now;
use base_discord::{
    requests::{
        changes::Target,
        messages::{
            self, Embed, Message,
            components::{Button, Component, Style},
        },
    },
    rights::permissions::VIEW_CHANNEL,
    server_content::{
        channel_changes::{self, ChannelSettings},
        channel_rules::NewRule,
        channels::Found,
        server::{self, kind},
    },
};
use base_writing::sent_values::cut_text;
use entities_support::{
    ticket::{ActiveModel, Model, TicketStatus},
    transcript,
};

const LONGEST_TOPIC: usize = 1024;

/// Why the ticket may not be restored now, `None` when it may: the second time waits
/// a day, the third a week. In the language of the page.
pub(crate) fn refusal(ticket: &Model, settings: &TicketSettings, lang: &Lang) -> Option<String> {
    let said = |key: &str, name: &str, value: i64| {
        let text = t(&format!("bot.y5_ticketLifecycleService_restore_{key}"));
        replaced(&text, &[(name, &value.to_string())])
    };
    if !matches!(ticket.status, TicketStatus::Closed | TicketStatus::Archived) {
        return Some(said("closed_only", "", 0));
    }
    if ticket.transcript_id.is_none() {
        return Some(said("no_transcript", "", 0));
    }
    let count = ticket.restore_count;
    if let Some(most) = most(ticket, settings, lang).filter(|most| count >= *most) {
        return Some(said("limit", "max", i64::from(most)));
    }

    let since = now() - ticket.last_restored_at?;
    let (waits, key, name, unit) = match count {
        1 => (TimeDelta::days(1), "wait_day", "hours", 3600),
        2 => (TimeDelta::days(7), "wait_week", "days", 86_400),
        _ => return None,
    };
    let left = (waits - since).num_milliseconds();
    let unit = unit * 1000;
    (left > 0).then(|| said(key, name, (left + unit - 1) / unit))
}

/// The times a ticket of its type may be restored, `None` without any limit.
fn most(ticket: &Model, settings: &TicketSettings, lang: &Lang) -> Option<i32> {
    let types = PanelType::all(settings, lang);
    let type_id = ticket.ticket_type_id.as_deref();
    let kind = types.iter().find(|kind| Some(kind.id.as_str()) == type_id);
    most_restored(settings, kind)
}

/// Restores the ticket, from the dashboard. Who calls checked [`refusal`]. Long: every
/// message kept is sent again, one after the other.
pub(crate) async fn restore(
    engine: &AEngine,
    ticket: Model,
    settings: &TicketSettings,
    actor: &Actor<'_>,
) -> Result<Model, NotDone> {
    let db = &engine.db;
    let lang = journal::spoken(engine, &ticket.guild_id).await;
    let transcript_id = ticket.transcript_id.clone().unwrap_or_default();
    let transcript = search!(transcript::Entity => Id eq transcript_id)
        .first(db)
        .await?;
    let missing = || NotDone::Failed("transcription introuvable".to_string());
    let kept = kept_messages::of(&transcript.ok_or_else(missing)?);

    let channel_id = make_channel(&ticket, settings, &lang).await?;
    replaying::replay(&channel_id, &kept, actor, &lang).await?;

    let limit = most(&ticket, settings, &lang);
    let count = ticket.restore_count + 1;
    let count = limit.map_or_else(|| count.to_string(), |most| format!("{count}/{most}"));
    let foot = own(
        &lang,
        "restored_footer",
        &[("id", &ticket.id), ("count", &count)],
    );
    let origin = own(&lang, "origin_dashboard", &[]);
    let nothing = own(&lang, "restored_no_description", &[]);
    let description = match ticket.description.as_str() {
        "" => nothing.as_str(),
        description => description,
    };
    let told = own(
        &lang,
        "restored_desc",
        &[
            ("actor", actor.username),
            ("actorId", actor.id),
            ("origin", &origin),
            ("reason", &ticket.reason),
            ("description", description),
        ],
    );
    let title = own(&lang, "restored_title", &[]);
    let told = Embed {
        footer: Some(foot.clone()),
        ..embed(title.clone(), told, journal::PRIMARY)
    };
    let button = |action: &str, style: Style, emoji: &str| {
        let label = own(&lang, &format!("button_{action}"), &[]);
        Button::new(style, format!("ticket:{action}:{}", ticket.id), label).with_emoji(emoji)
    };
    let buttons = vec![
        button("claim", Style::Primary, "🛠️"),
        button("close", Style::Danger, "🔒"),
    ];
    let message = Message::embed(told).with_components(vec![Component::buttons(buttons)]);
    messages::post(&channel_id, &message).await?;

    let restored_times = ticket.restore_count + 1;
    let mut open: ActiveModel = ticket.into();
    open.channel_id = Set(Some(channel_id.clone()));
    open.status = Set(TicketStatus::Open);
    open.restore_count = Set(restored_times);
    open.last_restored_at = Set(Some(now()));
    open.claimed_by_id = Set(None);
    open.claimed_by_name = Set(None);
    open.closed_by_id = Set(None);
    open.closed_by_name = Set(None);
    open.closed_at = Set(None);
    forget_automations(&mut open);
    forget_archives(&mut open);
    let ticket = open.update(db).await?;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);

    if let Some(log_channel) = settings.ticket_log_channel_id.as_deref() {
        let told = [
            ("user", ticket.username.as_str()),
            ("origin", &origin),
            ("actor", actor.username),
        ];
        let field = |key: &str, value: String| (own(&lang, key, &[]), value, true);
        let written = Embed {
            fields: vec![
                field("log_creator", format!("<@{}>", ticket.user_id)),
                field("log_restored_by", format!("<@{}>", actor.id)),
                field("log_new_channel", format!("<#{channel_id}>")),
            ],
            footer: Some(foot),
            ..embed(title, own(&lang, "log_desc", &told), journal::PRIMARY)
        };
        if !log_channel.is_empty() {
            journal::write(log_channel, &ticket.guild_id, written).await;
        }
    }
    Ok(ticket)
}

/// The bot's text of this step, with these values.
fn own(lang: &Lang, key: &str, values: &[(&str, &str)]) -> String {
    said_with(lang, &format!("y5_ticketLifecycleService_{key}"), values)
}

/// The channel of the ticket brought back, for who opened it and for the staff.
async fn make_channel(
    ticket: &Model,
    settings: &TicketSettings,
    lang: &Lang,
) -> Result<String, NotDone> {
    let guild_id = &ticket.guild_id;
    let server = server::server(guild_id).await?;
    let missing = || NotDone::Failed("serveur Discord introuvable".to_string());
    let server = (*server).as_ref().ok_or_else(missing)?;

    let wanted = [&ticket.category_id, &settings.ticket_category_id];
    let wanted = wanted.into_iter().flatten().find(|id| !id.is_empty());
    let category = match wanted {
        Some(category_id) => ticket_channel::read(category_id).await,
        None => None,
    };
    let is_there = |category: &Found| {
        category.kind == kind::CATEGORY && category.guild_id.as_deref() == Some(guild_id)
    };

    let mut rules = vec![
        NewRule::new(Target::Role(guild_id), 0, VIEW_CHANNEL),
        NewRule::new(Target::Member(&ticket.user_id), STAFF_RIGHTS, 0),
    ];
    for role_id in roles_there(server, ticket, settings) {
        rules.push(NewRule::new(Target::Role(&role_id), STAFF_RIGHTS, 0));
    }
    let name = ticket.username.chars().filter(char::is_ascii_alphanumeric);
    let mut name = name.collect::<String>().to_lowercase();
    if name.is_empty() {
        name = own(lang, "default_member", &[]);
    }
    let about = [
        ("user", ticket.username.as_str()),
        ("reason", ticket.reason.as_str()),
    ];
    let topic = own(lang, "restored_topic", &about);
    let made = ChannelSettings {
        name: Some(ticket_channel::cut(format!("ticket-{name}"))),
        kind: Some(kind::TEXT),
        topic: Some(cut_text(&topic, LONGEST_TOPIC).to_string()),
        parent_id: category.filter(is_there).map(|category| category.id),
        rules: Some(rules),
        ..ChannelSettings::default()
    };
    Ok(channel_changes::create(guild_id, &made, "").await?.id)
}
