//! `/confidential`, the message of the cell in a channel, and the form both open.
// Bot: commands/utility/wellbeing.ts.
use base_discord::requests::messages::Message;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{Form, TextField},
    sending::calls::{Call, CommandCall, ComponentCall, FormCall},
};
use guild_wellbeing::setup::help;
use runique::{prelude::*, translation::Lang};

use crate::{
    config_of,
    reports::{self, Answered, Exchanged, Found, LONGEST_REPORT, Reported},
};

/// The buttons that open the form; the rest says whether without a name.
pub const WRITE_BUTTON: &str = "wellbeing:open:";
/// The form of a report; the rest says whether without a name.
pub const REPORT_FORM: &str = "wellbeing:report:";
const WITHOUT_NAME: &str = "1";
const MESSAGE: &str = "message";
/// The most characters Discord takes in a message.
const LONGEST_MESSAGE: usize = 2000;

pub async fn run(call: &CommandCall) -> Result<(), Failed> {
    match call.path().as_slice() {
        ["resources"] => show_resources(call).await,
        ["track"] => track(call).await,
        ["reply"] => reply(call).await,
        _ => open_form(call, call.boolean("anonymous").unwrap_or(false)).await,
    }
}

pub async fn open_from_panel(call: &ComponentCall) -> Result<(), Failed> {
    let wanted = call.custom_id.strip_prefix(WRITE_BUTTON);
    open_form(call, wanted == Some(WITHOUT_NAME)).await
}

/// Where the cell sends who needs help: in their language, and for everybody.
pub async fn show_resources(call: &Call) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let config = config_of(&call.engine.db, guild_id).await?;
    let config = config.filter(|config| config.enabled);
    let resources = help::resources_of(config.as_ref());
    let resources = help::for_language(resources, call.user_locale());
    let text = if resources.is_empty() {
        said(call.lang, "wbc_resources_none")
    } else {
        let server = call.server_name().await.unwrap_or_default();
        help::in_words(&server, &resources)
    };
    call.answer_privately(&Message::text(text)).await
}

async fn open_form(call: &Call, is_anonymous: bool) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let config = config_of(&call.engine.db, guild_id).await?;
    if !config.is_some_and(|config| config.enabled && config.report_enabled) {
        let closed = Message::text(said(call.lang, "wbc_reports_off"));
        return call.answer_privately(&closed).await;
    }
    let (kind, title) = if is_anonymous {
        (WITHOUT_NAME, "wbc_modal_title_anonymous")
    } else {
        ("0", "wbc_modal_title")
    };
    let field = TextField::paragraph(MESSAGE)
        .hint(said(call.lang, "wbc_modal_ph"))
        .at_most(LONGEST_REPORT);
    let form = Form::new(format!("{REPORT_FORM}{kind}"), said(call.lang, title))
        .with(said(call.lang, "wbc_modal_label"), field);
    call.open_form(&form).await
}

pub async fn report(call: &FormCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let is_anonymous = call.custom_id.strip_prefix(REPORT_FORM) == Some(WITHOUT_NAME);
    let message = call.text(MESSAGE).unwrap_or_default();
    let author = reports::Reporter {
        id: &call.user_id,
        name: &call.user.name,
        is_anonymous,
    };
    let sent = reports::submit(&call.engine.db, guild_id, &author, message).await;
    let text = match sent {
        Ok(Reported::Sent { code }) => {
            let key = if is_anonymous {
                "wbc_sent_anonymous"
            } else {
                "wbc_sent"
            };
            said_with(call.lang, key, &[("code", &code)])
        }
        Ok(Reported::Closed) => said(call.lang, "wbc_reports_off"),
        Ok(Reported::TooSoon) => said(call.lang, "wbc_cooldown"),
        Ok(Reported::Empty) => said(call.lang, "wbc_empty"),
        Err(failure) => not_sent(call.lang, &failure),
    };
    call.edit_answer(&Message::text(text)).await
}

/// Logged without the member: who writes to the cell isn't named there.
fn not_sent(lang: Lang, failure: &Failed) -> String {
    tracing::error!(%failure, "message à la cellule non transmis");
    said(lang, "wbc_error")
}

async fn track(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let code = call.text("code").unwrap_or_default();
    let found = reports::look_up(&call.engine.db, guild_id, &call.user_id, code).await?;
    let (state, thread) = match found {
        Found::TooSoon => ("cooldown", Vec::new()),
        Found::Unknown => ("unknown", Vec::new()),
        Found::Report { state, thread } => (state, thread),
    };
    let mut text = said(call.lang, &format!("wbc_track_{state}"));
    if !thread.is_empty() {
        let lines: Vec<String> = thread.iter().map(|one| line(call.lang, one)).collect();
        text = format!("{text}\n\n{}", lines.join("\n"));
    }
    let text = cut_text(&text, LONGEST_MESSAGE);
    call.answer_privately(&Message::text(text)).await
}

fn line(lang: Lang, exchanged: &Exchanged) -> String {
    let key = if exchanged.is_from_reporter {
        "wbc_track_from_you"
    } else {
        "wbc_track_from_cell"
    };
    // Each line stays in the quote, else the end of a long message would leave it.
    let quoted = exchanged.text.replace('\n', "\n> ");
    said_with(lang, key, &[("message", &quoted)])
}

async fn reply(call: &CommandCall) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let code = call.text("code").unwrap_or_default();
    let message = call.text("message").unwrap_or_default();
    let db = &call.engine.db;
    let answered = reports::write_back(db, guild_id, &call.user_id, code, message).await;
    let text = match answered {
        Ok(Answered::Sent) => said(call.lang, "wbc_reply_sent"),
        Ok(Answered::TooSoon) => said(call.lang, "wbc_track_cooldown"),
        Ok(Answered::Unknown) => said(call.lang, "wbc_track_unknown"),
        Ok(Answered::Closed) => said(call.lang, "wbc_reply_closed"),
        Ok(Answered::Empty) => said(call.lang, "wbc_empty"),
        Err(failure) => not_sent(call.lang, &failure),
    };
    call.edit_answer(&Message::text(text)).await
}
