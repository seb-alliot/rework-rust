//! What the staff does with `/dc`: linking, separating, choosing the main account.
use runique::prelude::tracing;

use base_database::db::now;
use base_discord::requests::messages::{Embed, Message, tell};
use base_writing::format::iso_date;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::{
        embeds,
        panels::{SUCCESS, WARNING},
    },
    sending::calls::CommandCall,
};
use entities_sanctions::linked_account::LinkedAccountType;
use guild_members::double_accounts::{
    Linking, Pair, link_by_hand, said_by_hand, sent_decisions::make_main, unlink_by_hand,
};

use crate::{
    command::Both,
    group::{self, about},
};

pub async fn list(call: &CommandCall, guild_id: &str, target: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    group::show(call, guild_id, target, "dc_list_none").await
}

pub async fn choose_main(call: &CommandCall, guild_id: &str, account: &str) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    if !make_main(&call.engine, guild_id, &call.user_id, account).await? {
        let alone = about(call.lang, "dc_main_no_group", account);
        return call.edit_answer(&Message::text(alone)).await;
    }
    let mut answer = Message::text(about(call.lang, "dc_main_set", account));
    answer.embeds = group::drawn(call, guild_id, account)
        .await?
        .into_iter()
        .collect();
    call.edit_answer(&answer).await
}

pub async fn link(
    call: &CommandCall,
    guild_id: &str,
    both: Both<'_>,
    reason: Option<&str>,
) -> Result<(), Failed> {
    let Some(pair) = Pair::of(both.first, both.second) else {
        return Ok(());
    };
    call.answer_later().await?;
    let lang = call.lang;
    let usual_reason = said(lang, "dc_admin_reason");
    let linking = Linking {
        pair: &pair,
        kind: LinkedAccountType::Manual,
        reason: reason.unwrap_or(&usual_reason),
        metadata: Some(said_by_hand(&call.user_id)),
    };
    link_by_hand(&call.engine, guild_id, &call.user_id, linking).await?;
    let notes = reason.map_or_else(|| said(lang, "dc_linked_by_staff"), str::to_string);
    let told = Told {
        title: "dc_linked_dm_title",
        text: "dc_linked_dm_desc",
        color: SUCCESS,
        fields: vec![(said(lang, "dc_field_notes"), notes, false)],
    };
    tell_both(call, &both, told).await;
    answer_done(call, &both, "dc_linked_title", "dc_linked_desc").await
}

pub async fn unlink(call: &CommandCall, guild_id: &str, both: Both<'_>) -> Result<(), Failed> {
    call.answer_later().await?;
    if let Some(pair) = Pair::of(both.first, both.second) {
        unlink_by_hand(&call.engine, guild_id, &pair).await?;
    }
    let told = Told {
        title: "dc_unlinked_dm_title",
        text: "dc_unlinked_dm_desc",
        color: WARNING,
        fields: Vec::new(),
    };
    tell_both(call, &both, told).await;
    answer_done(call, &both, "dc_unlinked_title", "dc_unlinked_desc").await
}

async fn answer_done(
    call: &CommandCall,
    both: &Both<'_>,
    title: &str,
    text: &str,
) -> Result<(), Failed> {
    let (user1, user2) = both.mentioned();
    let done = said_with(call.lang, text, &[("user1", &user1), ("user2", &user2)]);
    let embed = embeds::success(call.lang, &said(call.lang, title), done).await;
    call.edit_answer(&Message::embed(embed)).await
}

/// What both accounts are told in private, by the names of its texts.
struct Told {
    title: &'static str,
    text: &'static str,
    color: u32,
    fields: Vec<(String, String, bool)>,
}

/// Whoever closed their private messages reads it in their notifications.
async fn tell_both(call: &CommandCall, both: &Both<'_>, told: Told) {
    let lang = call.lang;
    let server = call.server_name().await;
    let server = server.unwrap_or_else(|| said(lang, "dc_the_server"));
    let (user1, user2) = both.mentioned();
    let values = [("user1", &*user1), ("user2", &*user2), ("server", &*server)];
    let embed = Embed {
        title: said(lang, told.title),
        description: Some(said_with(lang, told.text, &values)),
        color: told.color,
        fields: told.fields,
        timestamp: iso_date(&now()),
        footer: Some(said_with(lang, "dc_footer_server", &[("server", &server)])),
        ..Embed::default()
    };
    for account in [both.first, both.second] {
        if let Err(refusal) = tell(account, Message::embed(embed.clone()), &server).await {
            tracing::debug!(
                why = refusal.in_full(),
                account,
                "compte non prévenu en privé"
            );
        }
    }
}
