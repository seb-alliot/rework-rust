//! Every account of a member, with the main one.
// Bot: linkedSanctionService.ts, `buildLinkedGroupEmbed`.
use runique::translation::Lang;

use base_discord::{
    requests::messages::{Embed, Message},
    server_content::server::ask_member,
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::{failures::Failed, moderators::may_moderate},
    language::{said, said_with},
    sending::calls::{Call, ComponentCall},
};
use guild_core::network::data_server;
use guild_moderation::applied_sanctions::linked_accounts::{accounts_of, main_of};

/// The button « Comptes liés » of the journals; the account follows.
pub const BUTTON: &str = "dc_group:";
const COLOR: u32 = 0x63_66_f1;
const LONGEST: usize = 4000;

pub async fn open(call: &ComponentCall) -> Result<(), Failed> {
    let account = call.custom_id.strip_prefix(BUTTON);
    let (Some(guild_id), Some(account)) = (call.guild_id.as_deref(), account) else {
        return Ok(());
    };
    if !may_moderate(call, guild_id).await? {
        let why = said(call.lang, "x2_ih_dc_no_permission");
        return call.answer_privately(&Message::text(why)).await;
    }
    call.answer_later_privately().await?;
    show(call, guild_id, account, "ls_group_none").await
}

/// Answers with the group of `account`, or with the text `if_alone`.
pub async fn show(
    call: &Call,
    guild_id: &str,
    account: &str,
    if_alone: &str,
) -> Result<(), Failed> {
    let answer = match drawn(call, guild_id, account).await? {
        Some(embed) => Message::embed(embed),
        None => Message::text(about(call.lang, if_alone, account)),
    };
    call.edit_answer(&answer).await
}

/// The text `key`, about an account.
pub fn about(lang: Lang, key: &str, account: &str) -> String {
    said_with(lang, key, &[("user", &format!("<@{account}>"))])
}

/// `None` for an account linked to no other.
pub async fn drawn(call: &Call, guild_id: &str, account: &str) -> Result<Option<Embed>, Failed> {
    let (db, lang) = (&call.engine.db, call.lang);
    let data_id = data_server(db, guild_id).await;
    let mut accounts = accounts_of(&**db, &data_id, account).await?;
    if accounts.len() < 2 {
        return Ok(None);
    }
    let main = main_of(db, &data_id, &accounts).await?;
    accounts.sort_by_key(|id| main.as_ref() != Some(id));

    let mut lines = Vec::with_capacity(accounts.len());
    for id in &accounts {
        let is_there = matches!(ask_member(guild_id, id).await, Ok(Some(_)));
        let marks = [
            (main.as_ref() == Some(id), "ls_group_primary_marker"),
            (!is_there, "ls_group_absent_marker"),
        ];
        let marks = marks.into_iter().filter(|(is_so, _)| *is_so);
        let marks: String = marks
            .map(|(_, mark)| format!(" · {}", said(lang, mark)))
            .collect();
        lines.push(format!("<@{id}> ({id}){marks}"));
    }
    let values = [
        ("user", &*format!("<@{account}>")),
        ("count", &accounts.len().to_string()),
    ];
    let described = format!(
        "{}\n\n{}",
        said_with(lang, "ls_group_desc", &values),
        lines.join("\n")
    );
    Ok(Some(Embed {
        title: said(lang, "ls_group_title"),
        color: COLOR,
        description: Some(cut_text(&described, LONGEST).to_string()),
        ..Embed::default()
    }))
}
