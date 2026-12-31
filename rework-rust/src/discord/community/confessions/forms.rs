//! The forms: writing a confession, a reply, why an author is read or a message reported.
use super::{
    FORM, REPLY, REPLY_FORM, REPORT, REPORT_FORM, REVEAL, REVEAL_FORM, is_admin, target_in,
    texts::tell,
};
use base_discord::requests::messages::menus::Choice;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::forms::{CheckboxField, Form, RadioField, TextField},
    sending::calls::{Call, ComponentCall},
};
use guild_confessions::{
    posts::{LONGEST_TEXT, Target, find},
    settings::Settings,
};

pub const CONTENT: &str = "content";
pub const REPLIES: &str = "replies";
pub const SENSITIVE: &str = "sensitive";
pub const NOTIFY: &str = "notify";
pub const REASON: &str = "reason";

/// The answers of [`REPLIES`].
const REPLIES_OPEN: &str = "open";
pub const REPLIES_CLOSED: &str = "closed";

/// At the end of the name of a form that said the staff would read the name of its author.
pub const STAFF_READS: &str = "staff";
const ADMIN_READS: &str = "admin";

const LONGEST_REASON: u16 = 300;

/// `/confession send`, and the button of the panel.
pub async fn open_new(call: &Call) -> Result<(), Failed> {
    let Some(guild_id) = &call.guild_id else {
        return Ok(());
    };
    let settings = Settings::read_or_usual(&call.engine.db, guild_id).await?;
    if settings.channel_id.is_none() {
        return tell(call, "conf_err_not_configured").await;
    }
    let word = |name: &str| said(call.lang, name);
    let answer = |value: &str, label: &str| Choice {
        label: word(label),
        value: value.to_string(),
        is_chosen: value == REPLIES_OPEN,
        ..Choice::default()
    };
    let replies = RadioField::of_choices(
        REPLIES,
        vec![
            answer(REPLIES_OPEN, "conf_form_replies_open"),
            answer(REPLIES_CLOSED, "conf_form_replies_closed"),
        ],
    );
    let name = format!("{FORM}{}", reader(&settings));
    let form = Form::new(name, word("conf_form_title"));
    let form = with_content(form, call, &settings, "conf_form_content")
        .with(word("conf_form_replies"), replies)
        .with_note(
            word("conf_sensitive"),
            word("conf_form_sensitive_hint"),
            CheckboxField::new(SENSITIVE),
        )
        .with_note(
            word("conf_form_notify"),
            word("conf_form_notify_hint"),
            CheckboxField::new(NOTIFY),
        );
    call.open_form(&form).await
}

/// What the form says of who reads the name, kept until it is sent.
fn reader(settings: &Settings) -> &'static str {
    if settings.show_author {
        STAFF_READS
    } else {
        ADMIN_READS
    }
}

fn with_content(form: Form, call: &Call, settings: &Settings, label: &str) -> Form {
    let notice = if settings.show_author {
        "conf_notice_staff"
    } else {
        "conf_notice_admin"
    };
    let content = TextField::paragraph(CONTENT).at_most(LONGEST_TEXT as u16);
    form.with_note(said(call.lang, label), said(call.lang, notice), content)
}

pub async fn open_reply(call: &ComponentCall) -> Result<(), Failed> {
    let (Some(guild_id), Some(target)) = (&call.guild_id, target_in(&call.custom_id, REPLY)) else {
        return Ok(());
    };
    let db = &call.engine.db;
    let settings = Settings::read_or_usual(db, guild_id).await?;
    let found = find(db, guild_id, &Target::confession(target.id)).await?;
    let confession = found.map(|found| found.confession);
    let open =
        confession.filter(|confession| confession.deleted_at.is_none() && confession.replies_open);
    let Some(confession) = open else {
        return tell(call, "conf_err_closed").await;
    };
    let number = confession.number.to_string();
    let title = said_with(call.lang, "conf_reply_title", &[("number", &number)]);
    let name = format!("{REPLY_FORM}{}:{}", confession.id, reader(&settings));
    let form = Form::new(name, title);
    call.open_form(&with_content(form, call, &settings, "conf_reply_content"))
        .await
}

pub async fn open_reveal(call: &ComponentCall) -> Result<(), Failed> {
    let Some(about) = about(call, REVEAL) else {
        return Ok(());
    };
    if !is_admin(call) {
        return tell(call, "conf_err_admin_only").await;
    }
    let word = |name: &str| said(call.lang, name);
    let reason = TextField::line(REASON).optional().at_most(LONGEST_REASON);
    let form = Form::new(format!("{REVEAL_FORM}{about}"), word("conf_btn_reveal")).with_note(
        word("conf_reveal_reason"),
        word("conf_reveal_notice"),
        reason,
    );
    call.open_form(&form).await
}

pub async fn open_report(call: &ComponentCall) -> Result<(), Failed> {
    let Some(about) = about(call, REPORT) else {
        return Ok(());
    };
    let word = |name: &str| said(call.lang, name);
    let reason = TextField::line(REASON).at_most(LONGEST_REASON);
    let form = Form::new(format!("{REPORT_FORM}{about}"), word("conf_btn_report")).with_note(
        word("conf_report_reason"),
        word("conf_report_notice"),
        reason,
    );
    call.open_form(&form).await
}

/// What the button is about, as its form names it too.
fn about<'a>(call: &'a ComponentCall, prefix: &str) -> Option<&'a str> {
    let about = call.custom_id.strip_prefix(prefix)?;
    Target::read(about).map(|_| about)
}
