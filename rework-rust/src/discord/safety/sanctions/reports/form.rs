//! The form of a report, opened by `/report`, or from the menu of a message or of a member.
// Bot: report.ts; reportInteractions.ts, `showReportModal`.
use runique::translation::Lang;
use twilight_model::{channel::Message, user::User};

use base_discord::requests::messages::menus::Choice;
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    screens::forms::{Form, MenuField, TextField},
    sending::calls::{Call, CommandCall},
};
use guild_moderation::bot_texts::said;
use guild_raid_protection::incidents::{CATEGORIES, category_name};

use super::{
    ACTION, CATEGORY, LONGEST_REASON, PREVENTIVE, REASON, SENT, URGENT, is_trusted, settings,
};

const LONGEST_NAME: usize = 24;
/// Only a message has it, which isn't asked.
const MESSAGE: &str = "MESSAGE";
const PROFILE: &str = "PROFILE";

pub async fn from_command(call: &CommandCall) -> Result<(), Failed> {
    let Some(target) = call.member("membre") else {
        return Ok(());
    };
    open(call, target.user, None, call.text("raison")).await
}

pub async fn from_member(call: &CommandCall) -> Result<(), Failed> {
    let Some(target) = call.target_member() else {
        return Ok(());
    };
    open(call, target.user, None, None).await
}

pub async fn from_message(call: &CommandCall) -> Result<(), Failed> {
    let Some(message) = call.target_message() else {
        return Ok(());
    };
    open(call, &message.author, Some(message), None).await
}

/// `written` is the reason typed already.
async fn open(
    call: &Call,
    target: &User,
    message: Option<&Message>,
    written: Option<&str>,
) -> Result<(), Failed> {
    let Some(guild_id) = call.guild_id.as_deref() else {
        return Ok(());
    };
    let settings = settings(&call.engine.db, guild_id).await?;
    let is_trusted = settings.is_some_and(|settings| is_trusted(call, &settings));
    let form = drawn(target, message, written, is_trusted, call.lang);
    call.open_form(&form).await
}

fn drawn(
    target: &User,
    message: Option<&Message>,
    written: Option<&str>,
    is_trusted: bool,
    lang: Lang,
) -> Form {
    let text = |key: &str| said(lang, key, &[]);
    let mut form = match message {
        Some(message) => Form::new(
            format!("{SENT}{}:{}:{}", target.id, message.channel_id, message.id),
            text("b2_report_modal_title"),
        ),
        None => {
            let name = [("user", cut_text(&target.name, LONGEST_NAME))];
            let title = said(lang, "rpi_modal_title_member", &name);
            let choices = CATEGORIES.iter().filter(|category| **category != MESSAGE);
            let choices = choices.map(|category| Choice {
                label: category_name(category, lang),
                value: category.to_string(),
                is_chosen: *category == PROFILE,
                ..Choice::default()
            });
            let field = MenuField::of_choices(CATEGORY, choices.collect());
            Form::new(format!("{SENT}{}:0:0", target.id), title)
                .with(text("rpi_modal_category_label"), field)
        }
    };

    let mut reason = TextField::paragraph(REASON)
        .hint(text("b2_report_modal_placeholder"))
        .at_most(LONGEST_REASON);
    if let Some(written) = written.filter(|written| !written.is_empty()) {
        reason = reason.holding(cut_text(written, LONGEST_REASON.into()));
    }
    form = form.with(text("b2_report_modal_label"), reason);

    if is_trusted {
        let actions = [
            ("rpi_action_normal", "NORMAL"),
            ("rpi_action_urgent", URGENT),
            ("rpi_action_preventive", PREVENTIVE),
        ];
        let actions = actions.map(|(label, value)| Choice {
            label: text(label),
            value: value.to_string(),
            is_chosen: value == "NORMAL",
            ..Choice::default()
        });
        let field = MenuField::of_choices(ACTION, actions.into());
        form = form.with(text("rpi_modal_action_label"), field);
    }
    form
}
