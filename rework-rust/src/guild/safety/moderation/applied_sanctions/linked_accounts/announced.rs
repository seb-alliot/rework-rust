//! The message of the journal about a sanction that went to linked accounts.
use runique::aliases::ADb;

use base_database::db::now;
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::{format::iso_date, sent_values::cut_text};
use entities_sanctions::sanction::Model;
use guild_core::language;
use guild_discord_logs::event_channel;

const EVENT: &str = "alt_sanction";
const COLOR: u32 = 0x6366f1;
const LONGEST_REASON: usize = 1000;
const LONGEST_LIST: usize = 1024;
/// What the bot shows the group of an account under.
const GROUP: &str = "dc_group:";

/// Why the accounts got it.
#[derive(Clone, Copy)]
pub(super) enum Why {
    Copied,
    /// They arrived while the sanction of another account still ran.
    Arrived,
    /// They wrote while the sanction of another account still ran.
    Evaded,
}

pub(super) async fn publish(
    db: &ADb,
    guild_id: &str,
    first: &Model,
    touched: &[String],
    left: &[String],
    why: Why,
) {
    if touched.is_empty() && left.is_empty() {
        return;
    }
    let lang = language::chosen(db, guild_id).await;
    let text = |key: &str| lang.get(&format!("bot.ls_{key}")).into_owned();
    let origin = first.target_user_id.as_str();
    let reason = match cut_text(&first.reason, LONGEST_REASON) {
        "" => "-",
        reason => reason,
    };
    let mut fields = vec![
        (text("log_origin"), format!("<@{origin}> ({origin})"), false),
        (text("log_reason"), reason.to_string(), false),
    ];
    for (name, accounts) in [("log_sanctioned", touched), ("log_pending", left)] {
        if !accounts.is_empty() {
            let listed: Vec<String> = accounts
                .iter()
                .map(|id| format!("<@{id}> ({id})"))
                .collect();
            let listed = listed.join("\n");
            fields.push((
                text(name),
                cut_text(&listed, LONGEST_LIST).to_string(),
                false,
            ));
        }
    }
    let embed = Embed {
        title: match why {
            Why::Copied => text("log_title_propagated").replace("{type}", first.kind.db_value()),
            Why::Arrived => text("log_title_join"),
            Why::Evaded => text("log_title_evasion"),
        },
        color: COLOR,
        fields,
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let group = Button::new(
        Style::Secondary,
        format!("{GROUP}{origin}"),
        text("btn_linked_accounts"),
    );
    let message = Message::embed(embed).with_components(vec![Component::buttons(vec![group])]);
    event_channel::publish(db, guild_id, EVENT, None, message).await;
}
