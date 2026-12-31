//! What the journals of the server keep of its temporary channels: a message in the channel
//! chosen for them, and a line on the dashboard.
pub mod clicks;
pub(crate) mod lifetime;
mod sending;

use runique::prelude::Utc;

use base_discord::requests::messages::{Author, Embed};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use discord_shared::language::{said, said_with};

use crate::{around::Around, writing::roles::Adjusted};

const USUAL_COLOUR: u32 = 0x45_7b9d;
const ERROR_COLOUR: u32 = 0xe6_3946;
const LONGEST_VALUE: usize = 1000;

/// Name, value, and whether it sits beside the others.
pub type Line = (String, String, bool);

/// The member who did it.
pub struct Actor {
    pub id: String,
    pub tag: String,
}

/// Something to note about a channel.
pub struct Entry<'a> {
    pub channel_id: &'a str,
    /// The category too can be left out of the journals: a temporary channel has no lasting
    /// identifier to choose.
    pub category_id: Option<&'a str>,
    /// `None` for the bot itself.
    pub actor: Option<Actor>,
    pub label: String,
    pub lines: Vec<Line>,
    pub is_error: bool,
}

/// Cut as the TypeScript bot does, with three dots.
fn cut(value: String) -> String {
    if length(&value) <= LONGEST_VALUE {
        return value;
    }
    let kept = cut_text(&value, LONGEST_VALUE - 3);
    format!("{kept}...")
}

/// Notes it. Nothing depends on it: a failure is only told in the logs.
pub async fn write(around: &Around, entry: Entry<'_>) {
    let lang = around.lang;
    let system = said(lang, "log_tempvoice_system");
    let channel_id = entry.channel_id;
    let (tag, member, author) = match &entry.actor {
        Some(Actor { id, tag }) => (
            tag.clone(),
            format!("<@{id}>\n{tag}\n`{id}`"),
            format!("<@{id}> ({tag})"),
        ),
        None => (system.clone(), system.clone(), system),
    };
    let label = entry.label;
    let mut fields: Vec<Line> = vec![
        (said(lang, "log_tempvoice_field_member"), member, true),
        (
            said(lang, "log_tempvoice_field_channel"),
            format!("<#{channel_id}>\n`{channel_id}`"),
            true,
        ),
        (
            said(lang, "log_tempvoice_field_action"),
            label.clone(),
            false,
        ),
    ];
    let lines = entry.lines.into_iter();
    fields.extend(lines.map(|(name, value, is_beside)| (name, cut(value), is_beside)));

    let embed = Embed {
        title: said(lang, "log_tempvoice_title"),
        author: Some(Author {
            name: tag.clone(),
            url: None,
        }),
        description: Some(format!("{author} — {label}")),
        color: if entry.is_error {
            ERROR_COLOUR
        } else {
            USUAL_COLOUR
        },
        fields,
        footer: Some(said_with(lang, "log_tempvoice_footer", &[("tag", &tag)])),
        timestamp: iso_date(&Utc::now().naive_utc()),
        ..Embed::default()
    };
    sending::send(around, embed, &tag, channel_id, entry.category_id).await;
}

/// `why` is said in the language of the server. Nobody knows any more the category of a
/// channel found gone.
pub async fn channel_removed(
    around: &Around,
    channel_id: &str,
    category_id: Option<&str>,
    owner_id: Option<&str>,
    why: String,
) {
    let lang = around.lang;
    let mut lines = vec![(said(lang, "log_tempvoice_field_reason"), why, false)];
    if let Some(owner_id) = owner_id {
        let owner = said(lang, "log_tempvoice_field_owner");
        lines.push((owner, format!("<@{owner_id}>"), true));
    }
    if let Some(lasted) = lifetime::of_channel(channel_id, lang) {
        lines.push((said(lang, "log_tempvoice_field_lifetime"), lasted, true));
    }
    let entry = Entry {
        channel_id,
        category_id,
        actor: None,
        label: said(lang, "log_tempvoice_deleted"),
        lines,
        is_error: false,
    };
    write(around, entry).await;
}

/// The channels that follow the category `category_id`, which changed: what its new rules
/// made of each role, told once.
pub async fn category_realigned(
    around: &Around,
    category_id: &str,
    channel_ids: &[String],
    adjusted: &[Adjusted],
) {
    let lang = around.lang;
    let name = |which: &str| said(lang, &format!("log_tempvoice_field_{which}"));
    let channels: Vec<String> = channel_ids.iter().map(|id| format!("<#{id}>")).collect();
    let told = |which: fn(&Adjusted) -> Option<bool>| {
        let lines = adjusted.iter().map(|one| {
            let whose = if one.id == around.guild_id {
                "@everyone".to_string()
            } else {
                format!("<@&{}>", one.id)
            };
            let writes = match which(one) {
                Some(true) => "allow",
                Some(false) => "deny",
                None => "unset",
            };
            let writes = said(lang, &format!("log_tempvoice_val_chat_{writes}"));
            format!("**{whose}** — {writes}")
        });
        lines.collect::<Vec<_>>().join("\n")
    };
    let why = said(lang, "log_tempvoice_reason_category_changed");
    let entry = Entry {
        channel_id: category_id,
        category_id: Some(category_id),
        actor: None,
        label: said(lang, "log_tempvoice_category_resync"),
        lines: vec![
            (name("reason"), why, true),
            (name("adjusted_channels"), channels.join(", "), false),
            (name("before"), told(|one| one.before), false),
            (name("after"), told(|one| one.after), false),
        ],
        is_error: false,
    };
    write(around, entry).await;
}
