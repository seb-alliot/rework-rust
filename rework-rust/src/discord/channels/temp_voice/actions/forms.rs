//! The forms of the channel: its seats, its name, its status. Discord takes one as the
//! first answer only, so nothing slow comes before; the rights are judged again when it is
//! sent.
use discord_shared::{
    checks::failures::Failed,
    screens::forms::{Form, TextField},
};
use guild_temp_voice::{
    acting::Action,
    generators::MOST_SEATS,
    renaming::{MOST_RENAMES, Quota},
};

use super::{Stop, allowed, channel_settings::LONGEST_STATUS};
use crate::{
    around::now_in_ms,
    clicks::{asked::FIELD, click::Click},
    journal::lifetime::in_words,
    panel::{PREFIX, icons::WARNING},
    texts::{panel, panel_with},
};

const LONGEST_NUMBER: u16 = 2;
const LONGEST_NAME: u16 = 50;

pub async fn ask_limit(click: &Click<'_>) -> Result<(), Stop> {
    allowed(click, Action::Limit)?;
    let most = MOST_SEATS.to_string();
    let label = panel_with(click.around.lang, "modal_limit_label", &[("max", &most)]);
    let field = TextField::line(FIELD).at_most(LONGEST_NUMBER);
    open(click, "limit", label, field).await
}

pub async fn ask_name(click: &Click<'_>) -> Result<(), Stop> {
    allowed(click, Action::Rename)?;
    let lang = click.around.lang;
    let now = now_in_ms();
    // The button is greyed then, but it may be an old one.
    if let Quota::NoneUntil(moment) = click.open.renames.quota(now) {
        let most = MOST_RENAMES.to_string();
        let duration = in_words(moment - now, lang);
        let values = [("max", most.as_str()), ("duration", duration.as_str())];
        let why = panel_with(lang, "rename_quota", &values);
        return Err(Stop::Told(click.icons.before(WARNING, &why)));
    }
    let label = panel(lang, "modal_rename_label");
    let field = TextField::line(FIELD).at_most(LONGEST_NAME);
    open(click, "rename", label, field).await
}

pub async fn ask_status(click: &Click<'_>) -> Result<(), Stop> {
    allowed(click, Action::ChangeStatus)?;
    let label = panel(click.around.lang, "modal_status_label");
    let field = TextField::line(FIELD).at_most(LONGEST_STATUS).optional();
    open(click, "status", label, field).await
}

async fn open(click: &Click<'_>, name: &str, label: String, field: TextField) -> Result<(), Stop> {
    // The channels had to be found again first, which was too long for a form.
    if click.call.has_begun() {
        return Err(Failed::Undelivered("fenêtre demandée après un accusé").into());
    }
    let text = |which: &str| panel(click.around.lang, &format!("modal_{name}_{which}"));
    let form = Form::new(format!("{PREFIX}{name}_modal"), text("title"))
        .with(label, field.hint(text("placeholder")));
    Ok(click.call.open_form(&form).await?)
}
