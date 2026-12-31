//! `/casier sheet`: what the moderators need to know of a member, on one card without
//! buttons, which can be shown to the whole channel.
// Bot: casier.ts, `executeSheet`; memberCaseService.ts, `buildMemberSheet`.
use std::cmp::Reverse;

use runique::prelude::*;

use super::{
    command::{is_account, take_back},
    frame::{BANNED, beside_picture, identifier},
    kinds,
    read::Case,
    summary::quoted,
};
use crate::{
    ink::{Ink, day, relative},
    rights::may_silence,
    stopped::Stopped,
};
use base_discord::requests::messages::{
    Message,
    components::{Button, Component, Style},
};
use base_writing::{format::on_one_line, sent_values::shortened};
use discord_shared::{
    checks::failures::Failed,
    messages::deleted_messages::deleted_by,
    sending::calls::{Call, CommandCall, ComponentCall},
};
use entities_measures::message_log as log;

/// Then the member.
pub const PUBLISH: &str = "modtools:sheet:public:";

const COLOR: u32 = 0x63_66f1;
const WHY: &str = "mt_sheet_error";

const SANCTIONS: usize = 3;
const LONGEST_REASON: usize = 60;
const LONGEST_NOTE: usize = 400;
const ACCOUNTS: usize = 5;
const MESSAGES: usize = 3;
const LONGEST_MESSAGE: usize = 120;

pub async fn show(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let Some(target) = call.member("member") else {
        return Ok(());
    };
    let user_id = target.user.id.to_string();
    let is_public = call.boolean("public").unwrap_or(false);
    if is_public {
        call.answer_later().await?;
    } else {
        call.answer_later_privately().await?;
    }
    let message = match drawn(call, guild_id, &user_id, is_public).await {
        Ok(sheet) => sheet,
        Err(error) => {
            let stopped = Stopped::from(error);
            Message::embed(stopped.shown(call.lang, "mt_error_title", WHY).await)
        }
    };
    call.edit_answer(&message).await
}

pub async fn publish(call: &ComponentCall) -> Result<(), Failed> {
    let user_id = call.custom_id.strip_prefix(PUBLISH).unwrap_or_default();
    let Some(guild_id) = call.guild_id.as_deref().filter(|_| is_account(user_id)) else {
        return Ok(());
    };
    if !may_silence(call).await? {
        return Ok(());
    }
    call.answer_later().await?;
    match drawn(call, guild_id, user_id, true).await {
        Ok(sheet) => call.edit_answer(&sheet).await,
        Err(error) => take_back(call, error.into(), WHY).await,
    }
}

async fn drawn(
    call: &Call,
    guild_id: &str,
    user_id: &str,
    is_public: bool,
) -> Result<Message, DbErr> {
    let db = &call.engine.db;
    let ink = Ink::of(call.lang).await;
    let (case, deleted) = tokio::join!(
        Case::read(db, guild_id, user_id, 0, ink),
        last_deleted(db, guild_id, user_id),
    );
    let case = case?;
    let ink = &case.ink;
    let mut parts = vec![
        beside_picture(who(&case), case.avatar()),
        Component::separator(true),
        Component::text(sanctions(&case)),
        Component::text(note(&case)),
    ];
    if !case.linked.is_empty() {
        let shown = case.linked.iter().take(ACCOUNTS);
        let shown: Vec<String> = shown.map(|id| format!("<@{id}>")).collect();
        let count = case.linked.len().to_string();
        let title = ink.say("mt_sheet_linked", &[("count", &count)]);
        let link = ink.icon("link");
        let shown = shown.join(" · ");
        parts.push(Component::text(format!("**{link} {title}**\n{shown}")));
    }
    let title = ink.say("mt_sheet_deleted", &[]);
    let lines: Vec<String> = deleted.iter().map(Deleted::line).collect();
    let lines = if lines.is_empty() {
        format!("*{}*", ink.say("mt_sheet_no_deleted", &[]))
    } else {
        lines.join("\n")
    };
    parts.push(Component::text(format!("**🗑️ {title}**\n{lines}")));
    parts.push(Component::separator(true));
    parts.push(identifier(&case));
    if !is_public {
        let publish = ink.say("mt_sheet_make_public", &[]);
        let open = ink.say("mt_sheet_open_case", &[]);
        parts.push(Component::buttons(vec![
            Button::new(Style::Primary, format!("{PUBLISH}{user_id}"), publish),
            Button::new(Style::Secondary, format!("case:open:{user_id}"), open)
                .with_emoji(&ink.icon("moderation")),
        ]));
    }
    let color = if case.is_banned { BANNED } else { COLOR };
    let sheet = Component::container(Some(color), parts);
    Ok(Message::components(vec![sheet]))
}

fn who(case: &Case) -> String {
    let ink = &case.ink;
    let status = if case.member.is_some() {
        "mt_sheet_status_member"
    } else if case.is_banned {
        "mt_sheet_status_banned"
    } else {
        "mt_sheet_status_left"
    };
    let date = |emoji: &str, text: &str, date: Option<NaiveDateTime>| {
        let date = date.map_or_else(|| ink.say("mt_sheet_unknown", &[]), day);
        format!("{} **{}** {date}", ink.icon(emoji), ink.say(text, &[]))
    };
    format!(
        "### {}\n<@{}> (`{}`) · {}\n{}\n{}",
        case.shown_name(),
        case.user_id,
        case.username(),
        ink.say(status, &[]),
        date("calendar", "mt_sheet_account_created", case.created_at()),
        date("clock", "mt_sheet_joined", case.joined_at()),
    )
}

fn sanctions(case: &Case) -> String {
    let ink = &case.ink;
    let counts = match kinds::counted(|kind| kinds::count_of(&case.by_kind, kind)) {
        counts if counts.is_empty() => counts,
        counts => format!(" `{counts}`"),
    };
    let latest = case.sanctions.iter().take(SANCTIONS).map(|given| {
        let sanction = &given.sanction;
        let kind = sanction.kind.db_value();
        format!(
            "{} **{}** · {} · {}",
            ink.icon(kinds::emoji(kind)),
            kinds::label(kind),
            shortened(&sanction.reason, LONGEST_REASON),
            relative(sanction.created_at),
        )
    });
    let latest: Vec<String> = latest.collect();
    let latest = if latest.is_empty() {
        format!("*{}*", ink.say("mt_sheet_no_sanctions", &[]))
    } else {
        latest.join("\n")
    };
    let title = ink.say("mt_sheet_sanctions", &[("count", &case.total.to_string())]);
    format!("**{} {title}**{counts}\n{latest}", ink.icon("moderation"))
}

fn note(case: &Case) -> String {
    let title = case.ink.say("mt_sheet_note", &[]);
    let note = match case.note() {
        Some(note) => quoted(&shortened(note, LONGEST_NOTE)),
        None => format!("*{}*", case.ink.say("mt_sheet_no_note", &[])),
    };
    format!("**📝 {title}**\n{note}")
}

struct Deleted {
    message_id: String,
    channel_id: String,
    content: String,
    files: usize,
    at: NaiveDateTime,
}

impl Deleted {
    fn line(&self) -> String {
        let files = match self.files {
            0 => String::new(),
            files => format!(" 📎{files}"),
        };
        let content = shortened(&on_one_line(&self.content), LONGEST_MESSAGE);
        let content = if content.is_empty() { "-" } else { &content };
        format!(
            "<#{}> · {}{files}\n> {content}",
            self.channel_id,
            relative(self.at),
        )
    }
}

/// Those `/snipe` remembers, then those of the archive when the server keeps one.
async fn last_deleted(db: &ADb, guild_id: &str, user_id: &str) -> Vec<Deleted> {
    let mut found: Vec<Deleted> = Vec::with_capacity(MESSAGES * 2);
    if let (Ok(guild), Ok(author)) = (guild_id.parse(), user_id.parse()) {
        let kept = deleted_by(guild, author, MESSAGES).into_iter();
        found.extend(kept.map(|message| Deleted {
            message_id: message.message_id.to_string(),
            channel_id: message.channel_id.to_string(),
            content: message.content,
            files: message.attachment_count,
            at: message.at,
        }));
    }
    let archived = search!(log::Entity =>
        GuildId eq guild_id, AuthorId eq user_id, DeletedAt not_null, desc DeletedAt)
    .limit(MESSAGES as u64)
    .all(db)
    .await;
    let archived = archived.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "messages supprimés de la fiche illisibles");
        Vec::new()
    });
    for message in archived {
        let is_known = found
            .iter()
            .any(|kept| kept.message_id == message.message_id);
        if let (Some(at), false) = (message.deleted_at, is_known) {
            found.push(Deleted {
                message_id: message.message_id,
                channel_id: message.channel_id,
                content: message.content,
                files: usize::from(message.has_attachment),
                at,
            });
        }
    }
    found.sort_by_key(|message| Reverse(message.at));
    found.truncate(MESSAGES);
    found
}
