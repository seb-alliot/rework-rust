//! `/signal` and its menu: reports an account to the owner of Kotbo, in private. Nothing is
//! written anywhere, and the staff of the server isn't told.
// Bot: signal.ts; interactionHandler.ts, `modal:signal:`.
use runique::{prelude::tracing, translation::Lang};

use base_database::db::now;
use base_discord::{
    requests::messages::{Embed, Message, tell},
    server_content::server,
};
use base_settings::SETTINGS;
use base_writing::{format::iso_date, sent_values::cut_text};
use discord_shared::{
    checks::failures::Failed,
    screens::{
        embeds,
        forms::{Form, TextField},
    },
    sending::calls::{Call, CommandCall, FormCall},
};
use guild_moderation::bot_texts::said;

/// The form of the menu: the member.
pub const SENT: &str = "modal:signal:";

/// The option of the command, and the field of the form.
const REASON: &str = "raison";
const LONGEST_NAME: usize = 20;
const LONGEST_REASON: u16 = 1000;
const YELLOW: u32 = 0xfe_e7_5c;

/// The account reported.
struct Target<'a> {
    id: &'a str,
    name: &'a str,
}

pub async fn from_command(call: &CommandCall) -> Result<(), Failed> {
    let (Some(target), Some(reason)) = (call.member("membre"), call.text(REASON)) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let id = target.user.id.to_string();
    let name = &target.user.name;
    report(call, &Target { id: &id, name }, reason).await
}

pub async fn open_form(call: &CommandCall) -> Result<(), Failed> {
    let Some(target) = call.target_member() else {
        return Ok(());
    };
    let name = [("user", cut_text(&target.user.name, LONGEST_NAME))];
    let title = said(call.lang, "b5_signal_modal_title", &name);
    let field = TextField::paragraph(REASON)
        .hint(said(call.lang, "b5_signal_modal_placeholder", &[]))
        .at_most(LONGEST_REASON);
    let form = Form::new(format!("{SENT}{}", target.user.id), title)
        .with(said(call.lang, "b5_signal_modal_label", &[]), field);
    call.open_form(&form).await
}

pub async fn receive(call: &FormCall) -> Result<(), Failed> {
    let id = call.custom_id.strip_prefix(SENT).unwrap_or_default();
    if id.is_empty() {
        return Ok(());
    }
    call.answer_later_privately().await?;
    let Some(account) = server::ask_user(id).await.ok().flatten() else {
        let title = said(call.lang, "x2_ih_signal_user_missing_title", &[]);
        let why = said(call.lang, "x2_ih_signal_user_missing_desc", &[]);
        let embed = embeds::failure(call.lang, &title, why).await;
        return call.edit_answer(&Message::embed(embed)).await;
    };
    let name = &account.username;
    let reason = call.text(REASON).unwrap_or_default().trim();
    report(call, &Target { id, name }, reason).await
}

/// Tells the owner, then who reports whether it went.
async fn report(call: &Call, target: &Target<'_>, reason: &str) -> Result<(), Failed> {
    let lang = call.lang;
    let embed = if is_told(call, target, reason).await {
        let title = said(lang, "b5_signal_sent_title", &[]);
        let user = format!("<@{}>", target.id);
        let sent = said(lang, "b5_signal_sent_desc", &[("user", &user)]);
        embeds::success(lang, &title, sent).await
    } else {
        let title = said(lang, "b5_signal_failed_title", &[]);
        let why = said(lang, "b5_signal_failed_desc", &[]);
        embeds::failure(lang, &title, why).await
    };
    call.edit_answer(&Message::embed(embed)).await
}

async fn is_told(call: &Call, target: &Target<'_>, reason: &str) -> bool {
    let Some(owner_id) = SETTINGS.discord_owner_id.as_deref() else {
        tracing::error!("DISCORD_CLIENT_OWNER_ID non configuré : signalement perdu");
        return false;
    };
    // The one of the server, English out of any.
    let guild_id = call.guild_id.as_deref();
    let lang = guild_id.map_or(Lang::En, |_| call.lang);
    let text = |key: &str| said(lang, &format!("y2_sig_{key}"), &[]);
    let server = match guild_id {
        Some(guild_id) => server::server(guild_id).await.ok(),
        None => None,
    };
    let server = server.as_deref().and_then(Option::as_ref);
    let server_name = match (server, guild_id) {
        (Some(server), _) => server.name.clone(),
        (None, Some(guild_id)) => guild_id.to_string(),
        (None, None) => said(call.lang, "y2_sig_dm", &[]),
    };
    let account = |id: &str, name: &str| format!("<@{id}> (`{id}` - @{name})");
    let reporter = account(&call.user_id, &call.user.name);
    let place = format!("{server_name} (`{}`)", guild_id.unwrap_or("N/A"));
    let embed = Embed {
        title: text("title"),
        description: Some(text("desc")),
        color: YELLOW,
        fields: vec![
            (text("target"), account(target.id, target.name), false),
            (text("reporter"), reporter, false),
            (text("server"), place, false),
            (text("reason"), reason.to_string(), false),
        ],
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let sent_from = said(lang, "y3_patch_sent_from", &[("server", &server_name)]);
    match tell(owner_id, Message::embed(embed), &sent_from).await {
        Ok(_) => true,
        Err(refusal) => {
            tracing::error!(%refusal, "signalement non transmis au propriétaire de Kotbo");
            false
        }
    }
}
