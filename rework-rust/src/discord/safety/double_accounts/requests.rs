//! The accounts a member says are theirs, left to the staff.
use runique::{prelude::*, sea_orm::DerivePartialModel};

use base_database::{db::now, server_part::ServerPart};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
    post,
};
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::PRIMARY,
    sending::calls::CommandCall,
};
use entities_sanctions::linked_account::LinkedAccountType;
use entities_servers::guild;
use guild_discord_logs::event_channel::channel_for;
use guild_members::double_accounts::{Linking, Pair, ask_for_link, said_by_hand};

use crate::command::{Both, refuse};

/// The event of the journals the requests are published under.
const EVENT: &str = "alt_validation";

impl Both<'_> {
    pub fn mentioned(&self) -> (String, String) {
        (format!("<@{}>", self.first), format!("<@{}>", self.second))
    }
}

/// The member links an account to theirs.
pub async fn link(
    call: &CommandCall,
    guild_id: &str,
    both: Both<'_>,
    reason: Option<&str>,
) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let (db, lang) = (&call.engine.db, call.lang);
    ask(call, guild_id, &both, reason).await?;
    if let Some(channel_id) = channel_for(db, guild_id, EVENT, None).await? {
        let staff = StaffRole::of_server(db, guild_id).await?;
        let staff = staff.and_then(|server| server.base_staff_role_id);
        let staff = staff.map_or_else(|| "Staff".to_string(), |role| format!("<@&{role}>"));
        let (user1, user2) = both.mentioned();
        let author = format!("<@{}>", call.user_id);
        let values = [
            ("staff", &*staff),
            ("author", &author),
            ("user1", &user1),
            ("user2", &user2),
        ];
        let why = reason.map_or_else(|| said(lang, "dc_reason_none"), str::to_string);
        let alert = Alert {
            title: "dc_pending_title",
            text: said_with(lang, "dc_pending_desc", &values),
            names: ["dc_field_account1", "dc_field_account2"],
            more: vec![(said(lang, "dc_field_reason"), why, false)],
        };
        let mut message = alert.drawn(call, &both);
        message.content = Some(format!("{staff} {user1} {user2}"));
        post(&channel_id, &message).await?;
    }
    let sent = said(lang, "dc_link_request_sent");
    call.edit_answer(&Message::text(sent)).await
}

/// The member says which account is their main one.
pub async fn report(call: &CommandCall, guild_id: &str, main: &str) -> Result<(), Failed> {
    if main == call.user_id {
        return refuse(call, "dc_report_self").await;
    }
    call.answer_later_privately().await?;
    let lang = call.lang;
    let answer = match channel_for(&call.engine.db, guild_id, EVENT, None).await? {
        // Nobody would see the request.
        None => "dc_no_log_config",
        Some(channel_id) => {
            let both = Both {
                first: &call.user_id,
                second: main,
            };
            ask(call, guild_id, &both, None).await?;
            let (author, main) = both.mentioned();
            let values = [("author", &*author), ("main", &*main)];
            let alert = Alert {
                title: "dc_report_title",
                text: said_with(lang, "dc_report_desc", &values),
                names: ["dc_field_alt", "dc_field_main"],
                more: Vec::new(),
            };
            post(&channel_id, &alert.drawn(call, &both)).await?;
            "dc_report_sent"
        }
    };
    call.edit_answer(&Message::text(said(lang, answer))).await
}

async fn ask(
    call: &CommandCall,
    guild_id: &str,
    both: &Both<'_>,
    reason: Option<&str>,
) -> Result<(), DbErr> {
    let Some(pair) = Pair::of(both.first, both.second) else {
        return Ok(());
    };
    let usual_reason = said(call.lang, "dc_good_faith_reason");
    let linking = Linking {
        pair: &pair,
        kind: LinkedAccountType::Manual,
        reason: reason.unwrap_or(&usual_reason),
        metadata: Some(said_by_hand(&call.user_id)),
    };
    ask_for_link(&call.engine, guild_id, &call.user_id, linking).await
}

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct StaffRole {
    base_staff_role_id: Option<String>,
}

/// What the staff reads of a request, by the names of its texts.
struct Alert {
    title: &'static str,
    text: String,
    /// What each account is called.
    names: [&'static str; 2],
    more: Vec<(String, String, bool)>,
}

impl Alert {
    /// With the buttons that confirm the link, or refuse it.
    fn drawn(self, call: &CommandCall, both: &Both<'_>) -> Message {
        let lang = call.lang;
        let Both { first, second } = both;
        let [first_name, second_name] = self.names;
        let account = |name: &str, id: &str| (said(lang, name), format!("<@{id}> ({id})"), true);
        let mut fields = vec![account(first_name, first), account(second_name, second)];
        fields.extend(self.more);
        let embed = Embed {
            title: said(lang, self.title),
            description: Some(self.text),
            color: PRIMARY,
            fields,
            timestamp: iso_date(&now()),
            ..Embed::default()
        };
        let button = |style, deed: &str, label: &str| {
            let name = format!("dc_{deed}_link:{first}:{second}");
            Button::new(style, name, said(lang, label))
        };
        let buttons = vec![
            button(Style::Success, "validate", "dc_btn_validate"),
            button(Style::Danger, "reject", "dc_btn_reject"),
        ];
        Message::embed(embed).with_components(vec![Component::buttons(buttons)])
    }
}
